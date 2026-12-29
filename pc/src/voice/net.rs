// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// A small runner for the voice pack's nets (Moonshine's encoder and merged decoder, int8 ONNX files) where no system ML
// is there to run them: Rust's own library and this file, nothing else. It reads a file's graph (a bare protobuf walk),
// works out once whatever hangs on fixed values alone, lays the int8 weights out for dot products, and then works out
// only what the wanted outputs need, letting each value go after its last reader. It knows the ops those files use, by
// ONNX's rules (opset 14): any other op, type or attribute is an Err, never a guess.
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::sync::{Arc, Mutex};

type Res<A> = Result<A, String>;

const MOST: usize = 1 << 26; // a tensor's most elements: past a minute of sound, short of all the memory for a damaged file
const WORTH: usize = 3_000_000; // the multiplications that pay for one more thread
const SHIFT: f32 = 12582912.; // (1.5 × 2^23: added, a small number is rounded, half to even, into the sum's low bits)

/// A tensor. Its values are shared: a clone costs next to nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct T {
    pub shape: Vec<usize>,
    pub data: Data,
}

macro_rules! kinds {
    ($($(#[$doc:meta])* $k:ident $t:ty),*) => {
        #[derive(Clone, Debug, PartialEq)]
        pub enum Data {
            $($(#[$doc])* $k(Arc<Vec<$t>>),)*
        }
        $(impl From<Vec<$t>> for Data {
            fn from(v: Vec<$t>) -> Data {
                Data::$k(Arc::new(v))
            }
        })*
        impl Data {
            fn len(&self) -> usize {
                match self { $(Data::$k(v) => v.len(),)* }
            }
            // (pick, whatever the type)
            #[inline(always)]
            fn pick(&self, at: usize, shape: &[usize], step: &[usize]) -> Data {
                match self { $(Data::$k(v) => pick(v, at, shape, step).into(),)* }
            }
        }
    };
}
kinds! {
    F f32,
    I i64,
    B bool,
    /// Quantized values, and the words' table.
    U u8,
    /// Weights.
    S i8,
    /// Int8 products, summed.
    N i32
}

impl T {
    pub fn f(shape: impl Into<Vec<usize>>, v: Vec<f32>) -> T {
        T::new((shape.into(), v))
    }
    pub fn i(shape: impl Into<Vec<usize>>, v: Vec<i64>) -> T {
        T::new((shape.into(), v))
    }
    pub fn b(shape: impl Into<Vec<usize>>, v: Vec<bool>) -> T {
        T::new((shape.into(), v))
    }
    pub fn floats(&self) -> Option<&[f32]> {
        if let Data::F(v) = &self.data { Some(v) } else { None }
    }
    fn new((shape, v): (Vec<usize>, impl Into<Data>)) -> T {
        T { shape, data: v.into() }
    }
}

fn fl(t: &T) -> Res<&[f32]> {
    t.floats().ok_or_else(|| "it takes floats".into())
}
fn int(t: &T) -> Res<&[i64]> {
    if let Data::I(v) = &t.data { Ok(v) } else { Err("it takes int64s".into()) }
}
// a scale, a start: one value and no more
fn one<A: Copy>(v: &[A]) -> Res<A> {
    if let [x] = v { Ok(*x) } else { Err(format!("{} values where it takes one", v.len())) }
}
fn zero_point(t: &T) -> Res<i32> {
    match &t.data {
        Data::U(v) => Ok(one(v)? as i32),
        Data::S(v) => Ok(one(v)? as i32),
        _ => Err("its zero point takes 8 bits".into()),
    }
}

// ---- the file: protobuf, message by message. A GraphProto's nodes (1), fixed tensors (5), inputs (11), outputs (12);
// a node's attributes may hold graphs of their own (If's two sides)
#[derive(Default)]
struct Raw {
    nodes: Vec<RawNode>,
    fixed: Vec<(String, T)>,
    ins: Vec<(String, Vec<i64>)>,
    outs: Vec<String>,
}
#[derive(Default)]
struct RawNode {
    op: String,
    ins: Vec<String>,
    outs: Vec<String>,
    attrs: Vec<Attr>,
}
#[derive(Default)]
struct Attr {
    name: String,
    kind: u64, // (which of the rest it is: 1 f, 2 i, 4 t, 5 g, 7 ints)
    f: f32,
    i: i64,
    ints: Vec<i64>,
    t: Option<T>,
    g: Option<Raw>,
}

fn varint(r: &mut impl Read) -> Res<u64> {
    let (mut v, mut c) = (0, [0]);
    for s in 0..10 {
        r.read_exact(&mut c).map_err(|_| "cut short")?;
        v |= ((c[0] & 0x7f) as u64) << (7 * s);
        if c[0] < 0x80 {
            return Ok(v);
        }
    }
    Err("damaged: a number without an end".into())
}

// what comes next in a message: a field's number, how many bytes its value takes, and the value if it's a varint
fn key(r: &mut impl Read) -> Res<(u64, u64, Option<u64>)> {
    let k = varint(r)?;
    Ok(match k & 7 {
        0 => (k >> 3, 0, Some(varint(r)?)),
        1 => (k >> 3, 8, None),
        2 => (k >> 3, varint(r)?, None),
        5 => (k >> 3, 4, None),
        _ => return Err("damaged: no such field".into()),
    })
}

// a message's fields one after the other: each one's number, its bytes, its value if it's a varint
fn fields(mut b: &[u8]) -> impl Iterator<Item = Res<(u64, &[u8], Option<u64>)>> {
    std::iter::from_fn(move || {
        (!b.is_empty()).then(|| {
            let (n, len, x) = key(&mut b)?;
            let (v, rest) = usize::try_from(len).ok().and_then(|l| b.split_at_checked(l)).ok_or("cut short")?;
            b = rest;
            Ok((n, v, x))
        })
    })
}
// the bytes of one of them (none if it isn't there)
fn part(b: &[u8], want: u64) -> Res<&[u8]> {
    fields(b).try_fold(&b[..0], |p, f| f.map(|(n, v, _)| if n == want { v } else { p }))
}
fn text(b: &[u8]) -> Res<String> {
    String::from_utf8(b.to_vec()).map_err(|_| "damaged: a name that isn't text".into())
}
// whole numbers, together or one at a time
fn ints(mut v: &[u8], x: Option<u64>, out: &mut Vec<i64>) -> Res<()> {
    out.extend(x.map(|x| x as i64));
    while !v.is_empty() {
        out.push(varint(&mut v)? as i64);
    }
    Ok(())
}
fn f32s(b: &[u8]) -> Vec<f32> {
    b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}

fn tensor(b: &[u8]) -> Res<(String, T)> {
    let (mut name, mut kind, mut dims, mut raw, mut floats, mut whole) = (String::new(), 0, Vec::new(), None, Vec::new(), Vec::new());
    for f in fields(b) {
        match f? {
            (1, v, x) => ints(v, x, &mut dims)?,
            (2, _, x) => kind = x.unwrap_or(0),
            (4, v, _) => floats.extend(f32s(v)),
            (5 | 7, v, x) => ints(v, x, &mut whole)?,
            (8, v, _) => name = text(v)?,
            (9, v, _) => raw = Some(v),
            _ => {}
        }
    }
    let shape = sizes(&dims)?;
    let n = count(&shape)?;
    let data: Data = match (kind, raw) {
        (1, None) => floats.into(),
        (1, Some(r)) if r.len() == 4 * n => f32s(r).into(),
        (2, None) => whole.iter().map(|&v| v as u8).collect::<Vec<_>>().into(),
        (2, Some(r)) => r.to_vec().into(),
        (3, None) => whole.iter().map(|&v| v as i8).collect::<Vec<_>>().into(),
        (3, Some(r)) => r.iter().map(|&v| v as i8).collect::<Vec<_>>().into(),
        (7, None) => whole.into(),
        (7, Some(r)) if r.len() == 8 * n => r.chunks_exact(8).map(|c| i64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]])).collect::<Vec<_>>().into(),
        _ => return Err(format!("{name}: a tensor of type {kind} isn't known here, or it's damaged")),
    };
    if data.len() != n {
        return Err(format!("{name}: {} values for {shape:?}", data.len()));
    }
    Ok((name, T { shape, data }))
}

// a ValueInfoProto: its name, and its type's (2) tensor's (1) shape (2), -1 where a size is open
fn value(b: &[u8]) -> Res<(String, Vec<i64>)> {
    let size = |d: &[u8]| fields(d).try_fold(-1, |s, f| f.map(|(n, _, x)| x.filter(|_| n == 1).map_or(s, |x| x as i64)));
    let dims = fields(part(part(part(b, 2)?, 1)?, 2)?).map(|d| size(d?.1)).collect::<Res<_>>()?;
    Ok((text(part(b, 1)?)?, dims))
}

fn attr(b: &[u8], deep: usize) -> Res<Attr> {
    let mut a = Attr::default();
    for f in fields(b) {
        match f? {
            (1, v, _) => a.name = text(v)?,
            (2, v, _) => a.f = f32s(v).first().copied().unwrap_or(0.),
            (3, _, x) => a.i = x.unwrap_or(0) as i64,
            (5, v, _) => a.t = Some(tensor(v)?.1),
            (6, v, _) if deep < 4 => {
                let mut g = Raw::default();
                fields(v).try_for_each(|f| f.and_then(|(n, v, _)| g.field(n, v, deep + 1)))?;
                a.g = Some(g);
            }
            (8, v, x) => ints(v, x, &mut a.ints)?,
            (20, _, x) => a.kind = x.unwrap_or(0),
            _ => {}
        }
    }
    Ok(a)
}

impl Raw {
    fn field(&mut self, n: u64, b: &[u8], deep: usize) -> Res<()> {
        match n {
            1 => {
                let mut node = RawNode::default();
                for f in fields(b) {
                    match f? {
                        (1, v, _) => node.ins.push(text(v)?),
                        (2, v, _) => node.outs.push(text(v)?),
                        (4, v, _) => node.op = text(v)?,
                        (5, v, _) => node.attrs.push(attr(v, deep)?),
                        (7, v, _) if !matches!(v, b"" | b"ai.onnx") => return Err(format!("ops of {} aren't known here", text(v)?)),
                        _ => {}
                    }
                }
                self.nodes.push(node);
            }
            5 => self.fixed.push(tensor(b)?),
            11 => self.ins.push(value(b)?),
            12 => self.outs.push(value(b)?.0),
            _ => {}
        }
        Ok(())
    }
}

// ---- the graph as it's run: every value a number, If's two sides graphs of their own over the same numbers
struct Graph {
    first: usize, // (its own values' numbers start here: below it, what it reads of the graph around it)
    nodes: Vec<Node>,
    outs: Vec<usize>,
}
struct Node {
    op: Op,
    ins: Vec<usize>,
    outs: Vec<usize>,
    by: i64,        // (what its attributes come to: a number — an axis, a stride, a yes or no —
    list: Vec<i64>, // a list — the axes' new order, a filter's size —
    f: f32,         // or a float — what it fills with, what it adds)
    sides: Option<Box<[Graph; 2]>>,
}

// the ops by their names in the files, and how many values each reads
macro_rules! ops {
    ($($op:ident $reads:pat),*) => {
        #[derive(Debug, Clone, Copy, PartialEq)]
        enum Op {
            If,
            Words, // (MatMul by a fixed table turned and unpacked, done on the table as it lies: Build::node)
            $($op,)*
        }
        fn op(name: &str, reads: usize) -> Res<Op> {
            match (name, reads) {
                $((stringify!($op), $reads) => Ok(Op::$op),)*
                _ => Err(format!("no such op is known here, of {reads} values")),
            }
        }
    };
}
ops!(Add 2, Sub 2, Mul 2, Div 2, Pow 2, Equal 2, Greater 2, Where 3, Neg 1, Sqrt 1, Sin 1, Cos 1, Erf 1, Tanh 1, Sigmoid 1,
    Softmax 1, Cast 1, Shape 1, Range 3, Expand 2, Reshape 2, Unsqueeze 2, Slice 3..=5, Gather 2, Concat 1.., Transpose 1,
    Trilu 1..=2, ConstantOfShape 1, ReduceMean 1, InstanceNormalization 3, DynamicQuantizeLinear 1, DequantizeLinear 3,
    MatMul 2, MatMulInteger 4, ConvInteger 4);

// a node's attributes, down to the ones its op goes by: the others may only say what these files say
fn way(op: Op, attrs: &[Attr], node: &mut Node) -> Res<()> {
    let used = std::cell::Cell::new(0);
    let find = |n: &str, kind: u64| attrs.iter().find(|a| a.name == n && a.kind == kind).inspect(|_| used.set(used.get() + 1));
    let num = |n: &str, or: i64| find(n, 2).map_or(or, |a| a.i);
    let list = |n: &str, or: &[i64]| find(n, 7).map_or(or.to_vec(), |a| a.ints.clone());
    let fine = match op {
        Op::Cast => num("to", 0) == 1, // (to floats alone)
        Op::Softmax => num("axis", -1) == -1,
        Op::Reshape => num("allowzero", 0) == 0,
        Op::Gather => { node.by = num("axis", 0); true }
        Op::Concat => { node.by = num("axis", i64::MAX); true }
        Op::Trilu => { node.by = num("upper", 1); true }
        Op::Transpose => { node.list = list("perm", &[]); true }
        Op::ReduceMean => { node.by = num("keepdims", 1); list("axes", &[]) == [-1] }
        Op::InstanceNormalization => { node.f = find("epsilon", 1).map_or(1e-5, |a| a.f); true }
        Op::ConstantOfShape => { node.f = find("value", 4).and_then(|a| a.t.as_ref()).map_or(Err("no value".into()), |t| one(fl(t)?))?; true }
        Op::ConvInteger => {
            node.by = one(&list("strides", &[1]))?;
            node.list = list("kernel_shape", &[]);
            node.by > 0 && num("group", 1) == 1 && list("dilations", &[1]) == [1] && list("pads", &[0, 0]) == [0, 0]
        }
        _ => true,
    };
    if fine && used.get() == attrs.len() { Ok(()) } else { Err("an attribute isn't known here, or says something else than it should".into()) }
}

type Names = HashMap<String, usize>;
struct Build {
    fixed: Vec<Option<T>>,       // (by its number, each value that's fixed)
    flat: HashMap<usize, usize>, // int8 weights → the same turned, a row for each output
    turned: HashMap<usize, usize>, // a fixed table's transpose → the table
    tables: HashMap<usize, [usize; 3]>, // … and that unpacked into floats → the table, its scale, its zero point
    room: usize, // (how many values more may be worked out at load: a damaged file's can't grow without end)
}

impl Build {
    fn new(&mut self, names: &mut Names, name: String, t: Option<T>) -> usize {
        names.insert(name, self.fixed.len());
        self.fixed.push(t);
        self.fixed.len() - 1
    }

    fn graph(&mut self, raw: Raw, mut names: Names) -> Res<(Graph, Names)> {
        let first = self.fixed.len();
        for (n, t) in raw.fixed {
            self.new(&mut names, n, Some(t));
        }
        for (n, _) in raw.ins {
            if !names.contains_key(&n) {
                self.new(&mut names, n, None);
            }
        }
        let mut nodes = Vec::new();
        for n in raw.nodes {
            let op = n.op.clone();
            nodes.extend(self.node(n, &mut names).map_err(|e| format!("{op}: {e}"))?);
        }
        let outs = raw.outs.iter().map(|o| names.get(o).copied().ok_or(format!("nothing makes {o}"))).collect::<Res<_>>()?;
        Ok((Graph { first, nodes, outs }, names))
    }

    // a node made ready to run — or worked out here and now, if all it reads is fixed
    fn node(&mut self, mut raw: RawNode, names: &mut Names) -> Res<Option<Node>> {
        let ins = raw.ins.iter().map(|i| names.get(i).copied().ok_or(format!("nothing before it makes {i}"))).collect::<Res<Vec<_>>>()?;
        let mut n = Node { op: Op::If, ins, outs: Vec::new(), by: 0, list: Vec::new(), f: 0., sides: None };
        if raw.op == "Constant" {
            let (Some(Attr { t: Some(t), .. }), None, 1, 0) = (raw.attrs.pop(), raw.attrs.pop(), raw.outs.len(), n.ins.len()) else { return Err("a tensor is all it may have".into()) };
            self.new(names, raw.outs.remove(0), Some(t));
            return Ok(None);
        }
        if raw.op == "If" {
            let mut side = |name: &str| raw.attrs.iter().position(|a| a.name == name).and_then(|i| raw.attrs.swap_remove(i).g).ok_or(format!("no {name}"));
            let (yes, no) = (side("then_branch")?, side("else_branch")?);
            let sides = [self.graph(no, names.clone())?.0, self.graph(yes, names.clone())?.0];
            if n.ins.len() != 1 || sides.iter().any(|g| g.outs.len() != raw.outs.len()) {
                return Err("its two sides don't fit it".into());
            }
            // (what its sides read of the graph around them counts as read here: made before it, kept till it's done)
            n.ins.extend(sides.iter().flat_map(|g| g.nodes.iter().flat_map(|n| &n.ins).chain(&g.outs).copied().filter(|&s| s < g.first)));
            n.sides = Some(Box::new(sides));
        } else {
            n.op = op(&raw.op, n.ins.len())?;
            way(n.op, &raw.attrs, &mut n)?;
            if raw.outs.len() != if n.op == Op::DynamicQuantizeLinear { 3 } else { 1 } {
                return Err(format!("{} values made", raw.outs.len()));
            }
        }
        if n.op == Op::MatMulInteger {
            n.ins[1] = self.flat(n.ins[1])?;
        }
        if let (Op::MatMul, Some(t)) = (n.op, self.tables.get(&n.ins[1.min(n.ins.len() - 1)])) {
            n.op = Op::Words;
            n.ins = vec![n.ins[0], t[0], t[1], t[2]];
        }
        // (the words' table is read as it lies by the last product too: never turned, nor unpacked to four times its size)
        let turn = n.op == Op::Transpose && (n.list.is_empty() || n.list == [1, 0]) && matches!(&self.fixed[n.ins[0]], Some(T { shape, data: Data::U(_) }) if shape.len() == 2);
        let known: Option<Vec<&T>> = n.ins.iter().map(|&s| self.fixed[s].as_ref()).collect();
        if let Some(known) = known.filter(|_| n.op != Op::If && !turn && self.room > 0) {
            for (o, t) in raw.outs.into_iter().zip(eval(&n, &known, 1)?) {
                self.room = self.room.saturating_sub(t.data.len());
                self.new(names, o, Some(t));
            }
            return Ok(None);
        }
        n.outs = raw.outs.into_iter().map(|o| self.new(names, o, None)).collect();
        if turn {
            self.turned.insert(n.outs[0], n.ins[0]);
        }
        if let (Op::DequantizeLinear, Some(&t)) = (n.op, self.turned.get(&n.ins[0])) {
            if self.fixed[n.ins[1]].is_some() && self.fixed[n.ins[2]].is_some() {
                self.tables.insert(n.outs[0], [t, n.ins[1], n.ins[2]]);
            }
        }
        Ok(Some(n))
    }

    // an int8 product's weights turned, once for every product that reads them. Not held twice: another op that wanted
    // them as they were finds nothing there, and says so
    fn flat(&mut self, w: usize) -> Res<usize> {
        if let Some(&f) = self.flat.get(&w) {
            return Ok(f);
        }
        let t = self.fixed[w].take().ok_or("its weights aren't fixed")?;
        let (Data::S(v), &[k, n]) = (&t.data, &t.shape[..]) else { return Err("its weights aren't a table of int8s".into()) };
        self.fixed.push(Some(T::new((vec![n, k], pick(v, 0, &[n, k], &[1, n])))));
        self.flat.insert(w, self.fixed.len() - 1);
        Ok(self.fixed.len() - 1)
    }
}

pub struct Net {
    /// The most threads a run may take: 4, or as many as the computer has.
    pub threads: usize,
    inputs: Vec<(String, Vec<i64>)>,
    ins: Vec<usize>,
    outputs: Vec<String>,
    graph: Graph,
    fixed: Vec<Option<T>>,
}

impl Net {
    pub fn load(path: &Path) -> Result<Net, String> {
        let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
        let size = f.metadata().map_err(|e| e.to_string())?.len();
        Net::read(std::io::BufReader::new(f), size)
    }

    // a ModelProto: its opset (8), its graph (7) — that gone into field by field as the file's read, so that no more than
    // one tensor's bytes ever lie in memory twice
    fn read(r: impl Read, size: u64) -> Res<Net> {
        let mut r = r.take(size);
        let (mut raw, mut end, mut opset, mut buf) = (Raw::default(), None, 0, Vec::new());
        while r.limit() > 0 {
            let inside = end.filter(|&e| r.limit() > e);
            let (n, len, _) = key(&mut r)?;
            let left = r.limit().checked_sub(len).filter(|&l| l >= inside.unwrap_or(0)).ok_or("cut short")?;
            if n == 7 && inside.is_none() {
                if end.replace(left).is_some() {
                    return Err("damaged: two graphs".into());
                }
                continue;
            }
            buf.clear();
            r.by_ref().take(len).read_to_end(&mut buf).map_err(|e| e.to_string())?;
            if r.limit() != left {
                return Err("cut short".into());
            }
            if inside.is_some() {
                raw.field(n, &buf, 0)?;
            } else if n == 8 && matches!(part(&buf, 1)?, b"" | b"ai.onnx") {
                opset = fields(&buf).try_fold(0, |v, f| f.map(|(n, _, x)| x.filter(|_| n == 2).unwrap_or(v)))?;
            }
        }
        if opset != 14 || raw.outs.is_empty() {
            return Err(format!("not a net of opset 14 (its opset: {opset}, its outputs: {})", raw.outs.len()));
        }
        let (outputs, mut inputs) = (raw.outs.clone(), raw.ins.clone());
        inputs.retain(|(n, _)| !raw.fixed.iter().any(|(f, _)| f == n));
        let mut b = Build { fixed: Vec::new(), flat: HashMap::new(), turned: HashMap::new(), tables: HashMap::new(), room: 1 << 22 };
        let (graph, names) = b.graph(raw, Names::new())?;
        let ins = inputs.iter().filter_map(|(n, _)| names.get(n).copied()).collect();
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(4);
        Ok(Net { threads, inputs, ins, outputs, graph, fixed: b.fixed })
    }

    /// The inputs' names and shapes (-1: open).
    pub fn inputs(&self) -> &[(String, Vec<i64>)] {
        &self.inputs
    }

    /// The wanted outputs, in the order they're asked for. Nothing they don't need is worked out, and an input they don't
    /// need may be left out.
    pub fn run(&self, ins: &[(&str, T)], want: &[&str]) -> Result<Vec<T>, String> {
        let mut vals = vec![None; self.fixed.len()];
        for (n, t) in ins {
            let i = self.inputs.iter().position(|(i, _)| i == n).ok_or(format!("no input {n}"))?;
            if count(&t.shape)? != t.data.len() {
                return Err(format!("{n}: {} values for {:?}", t.data.len(), t.shape));
            }
            vals[self.ins[i]] = Some(t.clone());
        }
        let want = want.iter().map(|w| Ok(self.graph.outs[self.outputs.iter().position(|o| o == w).ok_or(format!("no output {w}"))?])).collect::<Res<Vec<_>>>()?;
        self.go(&self.graph, &want, &mut vals)?;
        want.iter().map(|&s| self.value(s, &vals).cloned()).collect()
    }

    fn value<'a>(&'a self, s: usize, vals: &'a [Option<T>]) -> Res<&'a T> {
        let name = || self.ins.iter().position(|&i| i == s).map_or("a value it reads".into(), |i| self.inputs[i].0.clone());
        self.fixed[s].as_ref().or(vals[s].as_ref()).ok_or_else(|| format!("{} isn't there", name()))
    }

    fn go(&self, g: &Graph, want: &[usize], vals: &mut [Option<T>]) -> Res<()> {
        // (from the end: a node's needed if anything needed reads what it makes)
        let (mut reads, mut needed) = (vec![0u32; vals.len()], Vec::new());
        want.iter().for_each(|&s| reads[s] += 1);
        for n in g.nodes.iter().rev() {
            if n.outs.iter().any(|&s| reads[s] > 0) {
                n.ins.iter().for_each(|&s| reads[s] += 1);
                needed.push(n);
            }
        }
        for n in needed.into_iter().rev() {
            let made = self.node(n, &reads, vals).map_err(|e| format!("{:?}: {e}", n.op))?;
            for (&s, t) in n.outs.iter().zip(made) {
                vals[s] = Some(t).filter(|_| reads[s] > 0);
            }
            for &s in &n.ins {
                reads[s] -= 1;
                if reads[s] == 0 && s >= g.first {
                    vals[s] = None;
                }
            }
        }
        Ok(())
    }

    fn node(&self, n: &Node, reads: &[u32], vals: &mut [Option<T>]) -> Res<Vec<T>> {
        let Some(sides) = &n.sides else {
            return eval(n, &n.ins.iter().map(|&s| self.value(s, vals)).collect::<Res<Vec<_>>>()?, self.threads);
        };
        let Data::B(c) = &self.value(n.ins[0], vals)?.data else { return Err("it takes a bool".into()) };
        let g = &sides[one(c)? as usize];
        let want: Vec<usize> = g.outs.iter().zip(&n.outs).filter(|(_, &o)| reads[o] > 0).map(|(&s, _)| s).collect();
        self.go(g, &want, vals)?;
        // (an output nobody asked for: an empty one in its place, let go at once)
        let made = g.outs.iter().zip(&n.outs).map(|(&s, &o)| if reads[o] > 0 { self.value(s, vals).cloned() } else { Ok(T::f([0], Vec::new())) }).collect();
        want.iter().filter(|&&s| s >= g.first).for_each(|&s| vals[s] = None);
        made
    }
}

// ---- shapes: how many values, two of them made one by ONNX's broadcasting, values walked and picked by strides
fn sizes(v: &[i64]) -> Res<Vec<usize>> {
    v.iter().map(|&d| usize::try_from(d).map_err(|_| format!("a size of {d}"))).collect()
}

// (every shape comes past here: its sizes but the zeros multiply to MOST at most, so no part of one ever overflows)
fn count(shape: &[usize]) -> Res<usize> {
    let n = shape.iter().try_fold(1usize, |n, &d| n.checked_mul(d.max(1))).filter(|&n| n <= MOST && shape.len() < 9).ok_or("too large")?;
    Ok(if shape.contains(&0) { 0 } else { n })
}

fn both(a: &[usize], b: &[usize]) -> Res<Vec<usize>> {
    let r = a.len().max(b.len());
    let size = |s: &[usize], i: usize| if i + s.len() < r { 1 } else { s[i + s.len() - r] };
    let shape = (0..r).map(|i| match (size(a, i), size(b, i)) {
        (x, y) if x == y || y == 1 => Ok(x),
        (1, y) => Ok(y),
        _ => Err(format!("{a:?} and {b:?} don't fit")),
    }).collect::<Res<Vec<_>>>()?;
    count(&shape).map(|_| shape)
}

fn axis(a: i64, r: usize) -> Res<usize> {
    let r = r as i64;
    if (-r..r).contains(&a) { Ok(if a < 0 { a + r } else { a } as usize) } else { Err(format!("axis {a} of {r}")) }
}

// how far each axis of `shape` moves in a tensor of shape `s`: nowhere along one it has a single value for
fn steps(s: &[usize], shape: &[usize]) -> Vec<usize> {
    let (mut step, mut run) = (vec![0; shape.len()], 1);
    for (st, &d) in step.iter_mut().rev().zip(s.iter().rev()) {
        *st = if d == 1 { 0 } else { run };
        run *= d;
    }
    step
}

// every place of `shape` (none of it zero) in order: where it lies in each of the tensors stepped through
#[inline(always)]
fn walk<const N: usize>(shape: &[usize], step: [&[usize]; N], mut f: impl FnMut([usize; N])) {
    let (mut ix, mut at) = (vec![0; shape.len()], [0; N]);
    loop {
        f(at);
        // (on by one along the last axis that isn't at its end, those after it back to their starts)
        let Some(j) = (0..shape.len()).rev().find(|&j| ix[j] + 1 < shape[j]) else { return };
        for (a, s) in at.iter_mut().zip(step) {
            *a = *a + s[j] - (j + 1..shape.len()).map(|j| s[j] * ix[j]).sum::<usize>();
        }
        ix[j] += 1;
        ix[j + 1..].fill(0);
    }
}

// values picked by strides: from `at`, a step for each axis of the new shape — the last axes in runs where they can be
#[inline(always)]
fn pick<A: Copy>(v: &[A], at: usize, shape: &[usize], step: &[usize]) -> Vec<A> {
    let n = shape.iter().product();
    let mut out = Vec::with_capacity(n);
    if n == 0 {
        return out;
    }
    let (mut run, mut from) = (1, shape.len());
    while from > 0 && (shape[from - 1] == 1 || step[from - 1] == run) {
        from -= 1;
        run *= shape[from];
    }
    from = from.saturating_sub(1);
    let (len, by) = if run == n { (1, 0) } else { (shape[from], step[from]) };
    walk(&shape[..from], [step], |[p]| {
        let v = &v[at + p..];
        if run == 1 {
            out.extend((0..len).map(|i| v[i * by]));
        } else {
            (0..len).for_each(|i| out.extend_from_slice(&v[i * by..][..run]));
        }
    });
    out
}

// two tensors' values paired by broadcasting: the last axes in runs, where both are whole or one has a single value
#[inline(always)]
fn zip<A: Copy, B: Copy, C>((sa, a): (&[usize], &[A]), (sb, b): (&[usize], &[B]), f: impl Fn(A, B) -> C) -> Res<(Vec<usize>, Vec<C>)> {
    let shape = both(sa, sb)?;
    let n = count(&shape)?;
    let mut out = Vec::with_capacity(n);
    if n == 0 {
        return Ok((shape, out));
    }
    let (sa, sb) = (steps(sa, &shape), steps(sb, &shape));
    let (mut run, mut from, mut whole) = (1, shape.len(), (true, true));
    while from > 0 && (shape[from - 1] == 1 || run == 1 || whole == (sa[from - 1] > 0, sb[from - 1] > 0)) {
        from -= 1;
        if shape[from] > 1 {
            whole = (sa[from] > 0, sb[from] > 0);
            run *= shape[from];
        }
    }
    walk(&shape[..from], [&sa, &sb], |[p, q]| {
        let (x, y) = (a[p], b[q]);
        match whole {
            (true, true) => out.extend(a[p..p + run].iter().zip(&b[q..q + run]).map(|(&x, &y)| f(x, y))),
            (true, false) => out.extend(a[p..p + run].iter().map(|&x| f(x, y))),
            _ => out.extend(b[q..q + run].iter().map(|&y| f(x, y))),
        }
    });
    Ok((shape, out))
}

// ---- the sums: nearly all the time goes here
// a function made twice, the second time for processors with AVX2: whichever this one can take is picked as it's called
macro_rules! twice {
    ($(fn $name:ident($($a:ident: $t:ty),*) $(-> $r:ty)? $body:block)*) => {$(
        fn $name($($a: $t),*) $(-> $r)? {
            #[inline(always)]
            fn plain($($a: $t),*) $(-> $r)? $body
            #[cfg(target_arch = "x86_64")]
            if is_x86_feature_detected!("avx2") {
                #[target_feature(enable = "avx2")]
                fn avx2($($a: $t),*) $(-> $r)? {
                    plain($($a),*)
                }
                return unsafe { avx2($($a),*) }; // (it's there: just asked)
            }
            plain($($a),*)
        }
    )*};
}
twice! {
    // each row of x by each row of w, k long both
    fn dots(x: &[i16], w: &[i8], k: usize, out: &mut [i32]) {
        // (a loop of its own and of fixed length: what the compiler makes pmaddwd of)
        #[inline(always)]
        fn sum(x: &[i16; 32], w: &[i8; 32]) -> i32 {
            let mut s = 0i32;
            for j in 0..32 {
                s = s.wrapping_add(x[j] as i32 * w[j] as i32);
            }
            s
        }
        for (x, out) in x.chunks_exact(k).zip(out.chunks_exact_mut(w.len() / k)) {
            for (o, w) in out.iter_mut().zip(w.chunks_exact(k)) {
                let ((xs, x), (ws, w)) = (x.as_chunks::<32>(), w.as_chunks::<32>());
                let mut s = 0i32;
                for (x, w) in xs.iter().zip(ws) {
                    s = s.wrapping_add(sum(x, w));
                }
                *o = x.iter().zip(w).fold(s, |s, (&x, &w)| s.wrapping_add(x as i32 * w as i32));
            }
        }
    }

    // one row of a float product: each of a's values by its row of b, four at a time
    fn lines(a: &[f32], b: &[f32], out: &mut [f32]) {
        let n = out.len();
        for (a, b) in a.chunks(4).zip(b.chunks(4 * n)) {
            if let [p, q, r, s] = *a {
                let ((b0, b1), (b2, b3)) = (b[..2 * n].split_at(n), b[2 * n..].split_at(n));
                for ((((o, b0), b1), b2), b3) in out.iter_mut().zip(b0).zip(b1).zip(b2).zip(b3) {
                    *o += p * b0 + q * b1 + r * b2 + s * b3;
                }
            } else {
                for (p, b) in a.iter().zip(b.chunks_exact(n)) {
                    out.iter_mut().zip(b).for_each(|(o, b)| *o += p * b);
                }
            }
        }
    }

    // a row by each row of a table of bytes (z their zero, `by` their scale): sixteen sums side by side
    fn words(x: &[f32], table: &[u8], z: i32, by: f32, out: &mut [f32]) {
        let (xs, x) = x.as_chunks::<16>();
        for (o, t) in out.iter_mut().zip(table.chunks_exact(xs.len() * 16 + x.len())) {
            let (ts, t) = t.as_chunks::<16>();
            let mut s = [0f32; 16];
            for (x, t) in xs.iter().zip(ts) {
                for j in 0..16 {
                    s[j] += x[j] * (t[j] as i32 - z) as f32;
                }
            }
            *o = (s.iter().sum::<f32>() + x.iter().zip(t).map(|(x, &t)| x * (t as i32 - z) as f32).sum::<f32>()) * by;
        }
    }
}

// the rows of `out` worked out by up to `threads` threads, each taking the next few as it's free, where there's work
// enough to pay for them (one that can't be had only makes it slower)
fn share<A: Send>(threads: usize, work: usize, row: usize, out: &mut [A], f: impl Fn(usize, &mut [A]) + Sync) {
    let rows = out.len() / row;
    let threads = threads.min(work / WORTH).min(rows);
    if threads < 2 {
        return f(0, out);
    }
    let few = rows.div_ceil(threads * 4);
    let parts = Mutex::new(out.chunks_mut(few * row).enumerate());
    let job = || {
        while let Some((i, out)) = parts.lock().ok().and_then(|mut p| p.next()) {
            f(i * few, out);
        }
    };
    std::thread::scope(|s| {
        for _ in 1..threads {
            let _ = std::thread::Builder::new().spawn_scoped(s, job);
        }
        job();
    });
}

// e^x: whole powers of 2 by the float's own bits, the rest by its series. (No branches: the compiler does several at once)
#[inline(always)]
fn exp(x: f32) -> f32 {
    let x = if x > -87.3 { x } else { -87.3 };
    let x = if x < 88.7 { x } else { 88.7 };
    let t = x * std::f32::consts::LOG2_E + SHIFT;
    let n = t - SHIFT;
    let r = x - n * 0.693359375 + n * 2.1219444e-4; // (ln 2 in two parts)
    let p = poly(r, [1., 1., 1. / 2., 1. / 6., 1. / 24., 1. / 120., 1. / 720., 1. / 5040.]);
    p * f32::from_bits(t.to_bits().wrapping_add(127) << 23)
}
#[inline(always)]
fn poly<const N: usize>(x: f32, c: [f32; N]) -> f32 {
    c[..N - 1].iter().rev().fold(c[N - 1], |s, c| s * x + c)
}
// (erf and tanh: fits of our own for the smallest worst error, good to 2e-7)
#[inline(always)]
fn erf(x: f32) -> f32 {
    let a = if x.abs() < 4. { x.abs() } else { 4. };
    let near = x * poly(x * x, [1.1283791, -0.37612626, 0.112835854, -0.026853815, 0.0051883338, -0.00080102420, 0.000078540084]);
    let far = 1. - exp(-poly(a, [-0.00018804023, 1.1295785, 0.6332199, 0.10841858, -0.025208257, 0.0042045619, -0.00044133636, 0.00002168685]));
    if a < 1. { near } else { far.copysign(x) }
}
#[inline(always)]
fn tanh(x: f32) -> f32 {
    let near = x * poly(x * x, [0.99999988, -0.33331954, 0.13304538, -0.051822256, 0.015051389]);
    let far = 1. - 2. / (exp(2. * x.abs()) + 1.);
    if x.abs() < 0.625 { near } else { far.copysign(x) }
}

#[inline(always)]
fn sum(v: &[f32]) -> f32 {
    let (eights, rest) = v.as_chunks::<8>();
    let s = eights.iter().fold([0f32; 8], |s, v| std::array::from_fn(|j| s[j] + v[j]));
    s.iter().chain(rest).sum()
}
// the smallest and the largest, `from` counted among them
#[inline(always)]
fn range(v: &[f32], from: f32) -> (f32, f32) {
    let (sixteens, rest) = v.as_chunks::<16>();
    let less = |a: f32, b: f32| if b < a { b } else { a };
    let more = |a: f32, b: f32| if b > a { b } else { a };
    let (mut lo, mut hi) = ([from; 16], [from; 16]);
    for v in sixteens {
        lo = std::array::from_fn(|j| less(lo[j], v[j]));
        hi = std::array::from_fn(|j| more(hi[j], v[j]));
    }
    (lo.iter().chain(rest).fold(from, |a, &b| less(a, b)), hi.iter().chain(rest).fold(from, |a, &b| more(a, b)))
}

// ---- the ops, each by ONNX's own rules: `i` is what it reads (as many as it should: op), what it makes comes back
fn eval(n: &Node, i: &[&T], threads: usize) -> Res<Vec<T>> {
    let x = i[0];
    let (r, last) = (x.shape.len(), x.shape.last().copied().unwrap_or(1));
    macro_rules! pair {
        ($as:ident, $f:expr) => {
            T::new(zip((&x.shape, $as(x)?), (&i[1].shape, $as(i[1])?), $f)?)
        };
    }
    macro_rules! map {
        ($v:expr, $f:expr) => {
            T::f(&x.shape[..], $v.iter().map($f).collect())
        };
    }
    Ok(vec![match n.op {
        Op::Add if matches!(x.data, Data::I(_)) => pair!(int, i64::wrapping_add),
        Op::Add => pair!(fl, |p, q| p + q),
        Op::Sub => pair!(fl, |p, q| p - q),
        Op::Mul => pair!(fl, |p, q| p * q),
        Op::Div => pair!(fl, |p, q| p / q),
        Op::Pow => pair!(fl, |p: f32, q| if q == 2. { p * p } else { p.powf(q) }),
        Op::Equal => pair!(int, |p, q| p == q),
        Op::Greater => pair!(int, |p, q| p > q),
        Op::Where => {
            let Data::B(c) = &x.data else { return Err("it takes bools".into()) };
            let (shape, yes) = zip((&x.shape, c), (&i[1].shape, int(i[1])?), |c, p| c.then_some(p))?;
            T::new(zip((&shape, &yes), (&i[2].shape, int(i[2])?), |yes, no| yes.unwrap_or(no))?)
        }
        Op::Neg => map!(fl(x)?, |p| -p),
        Op::Sqrt => map!(fl(x)?, |p| p.sqrt()),
        Op::Sin => map!(fl(x)?, |p| p.sin()),
        Op::Cos => map!(fl(x)?, |p| p.cos()),
        Op::Erf => map!(fl(x)?, |&p| erf(p)),
        Op::Tanh => map!(fl(x)?, |&p| tanh(p)),
        Op::Sigmoid => map!(fl(x)?, |&p| 1. / (1. + exp(-p))),
        Op::Cast => match &x.data {
            Data::I(v) => map!(v, |&p| p as f32),
            Data::N(v) => map!(v, |&p| p as f32),
            Data::B(v) => map!(v, |&p| p as u8 as f32),
            _ => return Err("from a type that isn't known here".into()),
        },
        Op::Softmax => {
            let mut v = fl(x)?.to_vec();
            axis(-1, r)?;
            for row in v.chunks_mut(last.max(1)) {
                let top = range(row, row[0]).1;
                row.iter_mut().for_each(|p| *p = exp(*p - top));
                let by = 1. / sum(row);
                row.iter_mut().for_each(|p| *p *= by);
            }
            T::f(&x.shape[..], v)
        }
        Op::Shape => T::i([r], x.shape.iter().map(|&d| d as i64).collect()),
        Op::Range => {
            let (from, to, by) = (one(int(x)?)? as i128, one(int(i[1])?)? as i128, one(int(i[2])?)? as i128);
            if by == 0 {
                return Err("steps of 0".into());
            }
            let n = count(&[((to - from + by - by.signum()) / by).clamp(0, MOST as i128 + 1) as usize])?;
            T::i([n], (0..n as i128).map(|j| (from + j * by) as i64).collect())
        }
        Op::Expand => {
            let shape = both(&x.shape, &sizes(int(i[1])?)?)?;
            let data = x.data.pick(0, &shape, &steps(&x.shape, &shape));
            T { shape, data }
        }
        Op::Reshape => {
            let (mut shape, mut open, to) = (Vec::new(), None, int(i[1])?);
            for (j, &d) in to.iter().enumerate() {
                shape.push(match d {
                    0 => *x.shape.get(j).ok_or("a 0 past its axes")?,
                    -1 if open.replace(j).is_none() => 1,
                    d => usize::try_from(d).map_err(|_| format!("to a size of {d}"))?,
                });
            }
            let (n, m) = (x.data.len(), count(&shape)?);
            if let Some(j) = open {
                shape[j] = n.checked_div(m).ok_or("an open size beside a zero")?;
            }
            if count(&shape)? != n {
                return Err(format!("{:?} to {to:?}", x.shape));
            }
            T { shape, data: x.data.clone() }
        }
        Op::Unsqueeze => {
            let axes = int(i[1])?;
            let mut new = vec![false; r + axes.len()];
            for &a in axes {
                let a = axis(a, new.len())?;
                if std::mem::replace(&mut new[a], true) {
                    return Err(format!("axis {a} twice"));
                }
            }
            let mut old = x.shape.iter();
            let shape: Vec<_> = new.iter().map(|&n| if n { 1 } else { old.next().copied().unwrap_or(1) }).collect();
            count(&shape)?;
            T { shape, data: x.data.clone() }
        }
        Op::Slice => {
            let (from, to) = (int(i[1])?, int(i[2])?);
            let axes = i.get(3).map_or(Ok((0..from.len() as i64).collect()), |t| int(t).map(<[i64]>::to_vec))?;
            let by = i.get(4).map_or(Ok(vec![1; from.len()]), |t| int(t).map(<[i64]>::to_vec))?;
            if [to.len(), axes.len(), by.len()] != [from.len(); 3] {
                return Err("its starts, ends, axes and steps don't fit".into());
            }
            let (mut shape, mut step, mut at, mut done) = (x.shape.clone(), steps(&x.shape, &x.shape), 0, vec![false; r]);
            for (j, &by) in by.iter().enumerate() {
                let a = axis(axes[j], r)?;
                if by < 1 || std::mem::replace(&mut done[a], true) {
                    return Err(format!("steps of {by} on axis {a}, or that axis twice"));
                }
                let d = x.shape[a] as i64;
                let place = |p: i64| if p < 0 { p.saturating_add(d) } else { p }.clamp(0, d) as usize;
                let (from, to, by) = (place(from[j]), place(to[j]), by.min(MOST as i64) as usize);
                shape[a] = to.saturating_sub(from).div_ceil(by);
                at += from * step[a];
                step[a] *= by;
            }
            let data = x.data.pick(at, &shape, &step);
            T { shape, data }
        }
        Op::Transpose => {
            let perm = if n.list.is_empty() { (0..r).rev().collect() } else { n.list.iter().map(|&p| axis(p, r)).collect::<Res<Vec<_>>>()? };
            if perm.len() != r || (0..r).any(|a| !perm.contains(&a)) {
                return Err(format!("{:?} by {perm:?}", x.shape));
            }
            let step = steps(&x.shape, &x.shape);
            let (shape, step): (Vec<_>, Vec<_>) = perm.iter().map(|&p| (x.shape[p], step[p])).unzip();
            let data = x.data.pick(0, &shape, &step);
            T { shape, data }
        }
        Op::Gather => {
            let a = axis(n.by, r)?;
            let d = x.shape[a];
            let ix = int(i[1])?.iter().map(|&g| usize::try_from(if g < 0 { g + d as i64 } else { g }).ok().filter(|&g| g < d).ok_or(format!("{g} of {d}"))).collect::<Res<Vec<_>>>()?;
            let (outer, run) = (x.shape[..a].iter().product::<usize>(), x.shape[a + 1..].iter().product::<usize>());
            let shape = [&x.shape[..a], &i[1].shape, &x.shape[a + 1..]].concat();
            count(&shape)?;
            let places = (0..outer).flat_map(|o| ix.iter().map(move |g| (o * d + g) * run));
            let data = match &x.data {
                Data::I(v) => places.flat_map(|p| &v[p..p + run]).copied().collect::<Vec<_>>().into(),
                Data::U(v) => places.flat_map(|p| &v[p..p + run]).copied().collect::<Vec<_>>().into(),
                _ => return Err("it takes int64s or uint8s".into()),
            };
            T { shape, data }
        }
        Op::Concat => {
            let a = axis(n.by, r)?;
            let mut shape = x.shape.clone();
            for t in &i[1..] {
                if t.shape.len() != r || (0..r).any(|j| j != a && t.shape[j] != shape[j]) {
                    return Err(format!("{shape:?} and {:?}", t.shape));
                }
                shape[a] += t.shape[a];
            }
            count(&shape)?;
            // (a run of each in turn, over and over)
            fn join<'a, A: Copy + 'a>(i: &[&'a T], a: usize, of: impl Fn(&'a T) -> Res<&'a [A]>) -> Res<Vec<A>> {
                let parts = i.iter().map(|t| Ok((of(t)?, t.shape[a..].iter().product::<usize>()))).collect::<Res<Vec<_>>>()?;
                let turns = 0..i[0].shape[..a].iter().product::<usize>();
                Ok(turns.flat_map(|o| parts.iter().flat_map(move |&(p, run)| &p[o * run..][..run])).copied().collect())
            }
            if let Data::I(_) = x.data { T::i(shape, join(i, a, int)?) } else { T::f(shape, join(i, a, fl)?) }
        }
        Op::Trilu => {
            let k = i.get(1).map_or(Ok(0), |k| one(int(k)?))?;
            if r < 2 {
                return Err(format!("{:?} has no rows", x.shape));
            }
            let mut v = fl(x)?.to_vec();
            for (j, p) in v.iter_mut().enumerate() {
                let off = (j % last) as i64 - (j / last % x.shape[r - 2]) as i64;
                if if n.by != 0 { off < k } else { off > k } {
                    *p = 0.;
                }
            }
            T::f(&x.shape[..], v)
        }
        Op::ConstantOfShape => {
            let shape = sizes(int(x)?)?;
            let v = vec![n.f; count(&shape)?];
            T::f(shape, v)
        }
        Op::ReduceMean => {
            let v = fl(x)?;
            if r == 0 || last == 0 {
                return Err(format!("nothing to take the mean of in {:?}", x.shape));
            }
            let mut shape = x.shape.clone();
            shape[r - 1] = 1;
            shape.truncate(if n.by != 0 { r } else { r - 1 });
            T::f(shape, v.chunks_exact(last).map(|v| sum(v) / last as f32).collect())
        }
        Op::InstanceNormalization => {
            let (v, by, plus) = (fl(x)?, fl(i[1])?, fl(i[2])?);
            if r < 3 || v.is_empty() || by.len() != x.shape[1] || plus.len() != x.shape[1] {
                return Err(format!("{:?} by {:?} and {:?}", x.shape, i[1].shape, i[2].shape));
            }
            let mut out = Vec::with_capacity(v.len());
            for (v, (by, plus)) in v.chunks_exact(x.shape[2..].iter().product()).zip(by.iter().zip(plus).cycle()) {
                let of = |f: &dyn Fn(f64) -> f64| v.iter().map(|&p| f(p as f64)).sum::<f64>() / v.len() as f64;
                let mean = of(&|p| p);
                let by = by / (of(&|p| (p - mean) * (p - mean)) as f32 + n.f).sqrt();
                let plus = plus - mean as f32 * by;
                out.extend(v.iter().map(|p| p * by + plus));
            }
            T::f(&x.shape[..], out)
        }
        Op::DynamicQuantizeLinear => {
            // (the range always takes in 0; a half is rounded to the even number, and what's past a byte's ends held there)
            let v = fl(x)?;
            let (lo, hi) = range(v, 0.);
            let by = if lo == hi { 1. } else { (hi - lo) / 255. };
            let zero = (-lo / by).clamp(0., 255.).round_ties_even();
            let (lo, hi, z) = (-zero, 255. - zero, zero as u8);
            let q: Vec<u8> = v.iter().map(|&p| {
                let p = p / by;
                let p = if p > lo { p } else { lo };
                let p = if p < hi { p } else { hi };
                ((p + SHIFT).to_bits() as u8).wrapping_add(z)
            }).collect();
            return Ok(vec![T::new((x.shape.clone(), q)), T::f([], vec![by]), T::new((vec![], vec![z]))]);
        }
        Op::DequantizeLinear => {
            let (Data::U(v), by, z) = (&x.data, one(fl(i[1])?)?, zero_point(i[2])?) else { return Err("it takes uint8s".into()) };
            map!(v, |&p| (p as i32 - z) as f32 * by)
        }
        Op::MatMul => {
            let (a, b, q) = (fl(x)?, fl(i[1])?, i[1].shape.len());
            if r < 2 || q < 2 || last != i[1].shape[q - 2] || a.is_empty() || b.is_empty() {
                return Err(format!("{:?} by {:?}", x.shape, i[1].shape));
            }
            let (m, k, n) = (x.shape[r - 2], last, i[1].shape[q - 1]);
            // (the axes before the last two broadcast like any others: which of a's tables goes with which of b's)
            let (sa, sb) = (&x.shape[..r - 2], &i[1].shape[..q - 2]);
            let tables = |s: &[usize]| (0..s.iter().product()).collect::<Vec<usize>>();
            let (mut shape, pairs) = zip((sa, &tables(sa)), (sb, &tables(sb)), |p, q| (p, q))?;
            shape.extend([m, n]);
            let mut out = vec![0f32; count(&shape)?];
            share(threads, out.len().saturating_mul(k), n, &mut out, |at, out| {
                for (row, out) in (at..).zip(out.chunks_exact_mut(n)) {
                    let (p, q) = pairs[row / m];
                    lines(&a[(p * m + row % m) * k..][..k], &b[q * k * n..][..k * n], out);
                }
            });
            T::f(shape, out)
        }
        Op::Words => {
            let (a, Data::U(t), by, z) = (fl(x)?, &i[1].data, one(fl(i[2])?)?, zero_point(i[3])?) else { return Err("it takes uint8s".into()) };
            let (n, k) = (i[1].shape[0], i[1].shape[1]);
            if r < 2 || last != k || t.is_empty() {
                return Err(format!("{:?} by {:?} turned", x.shape, i[1].shape));
            }
            let shape = [&x.shape[..r - 1], &[n]].concat();
            let mut out = vec![0f32; count(&shape)?];
            for (a, out) in a.chunks_exact(k).zip(out.chunks_exact_mut(n)) {
                share(threads, n * k, 1, out, |at, out| words(a, &t[at * k..], z, by, out));
            }
            T::f(shape, out)
        }
        Op::MatMulInteger | Op::ConvInteger => {
            let (Data::U(v), Data::S(w), z, zw) = (&x.data, &i[1].data, zero_point(i[2])? as i16, zero_point(i[3])?) else { return Err("it takes uint8s by int8s".into()) };
            let fit = || Err(format!("{:?} by {:?}", x.shape, i[1].shape));
            if w.is_empty() || v.is_empty() {
                return fit();
            }
            // (the weights' own zero, nought in these files: their sum less it times the row's)
            let sums = |x: &[i16], k: usize, out: &mut [i32]| {
                dots(x, w, k, out);
                for (x, out) in x.chunks_exact(k).zip(out.chunks_exact_mut(w.len() / k)).filter(|_| zw != 0) {
                    let less = x.iter().fold(0i32, |s, &x| s.wrapping_add(x as i32)).wrapping_mul(zw);
                    out.iter_mut().for_each(|o| *o = o.wrapping_sub(less));
                }
            };
            if n.op == Op::MatMulInteger {
                let &[n, k] = &i[1].shape[..] else { return fit() };
                if r == 0 || last != k {
                    return fit();
                }
                let v: Vec<i16> = v.iter().map(|&v| v as i16 - z).collect();
                let shape = [&x.shape[..r - 1], &[n]].concat();
                let mut out = vec![0; count(&shape)?];
                share(threads, out.len().saturating_mul(k), n, &mut out, |at, out| sums(&v[at * k..], k, out));
                T::new((shape, out))
            } else {
                let (&[1, c, l], &[f, d, k]) = (&x.shape[..], &i[1].shape[..]) else { return fit() };
                if c != d || l < k || !(n.list.is_empty() || n.list == [k as i64]) {
                    return fit();
                }
                // (each stretch of the sound the filters lie on is a row, by all of them; then filters first, as it should be)
                let (by, size) = (usize::try_from(n.by).map_err(|e| e.to_string())?, c * k);
                let m = (l - k) / by + 1;
                let mut out = vec![0; count(&[m, f])?];
                share(threads, out.len().saturating_mul(size), f, &mut out, |at, out| {
                    let mut row = vec![0i16; size];
                    for (at, out) in (at..).zip(out.chunks_exact_mut(f)) {
                        for (row, v) in row.chunks_exact_mut(k).zip(v.chunks_exact(l)) {
                            row.iter_mut().zip(&v[at * by..]).for_each(|(p, &v)| *p = v as i16 - z);
                        }
                        sums(&row, size, out);
                    }
                });
                T::new((vec![1, f, m], pick(&out, 0, &[f, m], &[1, f])))
            }
        }
        Op::If => return Err("it isn't worked out here".into()),
    }])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn num(name: &str, i: i64) -> Attr {
        Attr { name: name.into(), kind: 2, i, ..Default::default() }
    }
    fn list(name: &str, v: &[i64]) -> Attr {
        Attr { name: name.into(), kind: 7, ints: v.to_vec(), ..Default::default() }
    }
    fn of<A: Clone>(shape: &[usize], v: &[A]) -> T
    where
        Data: From<Vec<A>>,
    {
        T::new((shape.to_vec(), v.to_vec()))
    }
    // an op by its name, with its attributes and what it reads
    fn run(name: &str, attrs: Vec<Attr>, i: &[T], threads: usize) -> Res<Vec<T>> {
        let mut n = Node { op: op(name, i.len())?, ins: vec![], outs: vec![], by: 0, list: vec![], f: 0., sides: None };
        way(n.op, &attrs, &mut n)?;
        eval(&n, &i.iter().collect::<Vec<_>>(), threads)
    }
    macro_rules! gives {
        ($name:literal [$($a:expr),*] $($i:expr),+ => $($o:expr),+) => { assert_eq!(run($name, vec![$($a),*], &[$($i),+], 1), Ok(vec![$($o),+]), $name) };
    }
    macro_rules! fails {
        ($name:literal [$($a:expr),*] $($i:expr),+) => { assert!(run($name, vec![$($a),*], &[$($i),+], 1).is_err(), $name) };
    }

    #[test]
    fn quantized() {
        // (0 always in the range; halves to the even number, the zero point's too; held at a byte's ends)
        gives!("DynamicQuantizeLinear" [] of(&[5], &[0f32, 255., 0.5, 1.5, 2.5]) => of(&[5], &[0u8, 255, 0, 2, 2]), of(&[], &[1f32]), of(&[], &[0u8]));
        gives!("DynamicQuantizeLinear" [] of(&[3], &[-1.5f32, 253.5, 0.4]) => of(&[3], &[0u8, 255, 2]), of(&[], &[1f32]), of(&[], &[2u8]));
        gives!("DynamicQuantizeLinear" [] of(&[2], &[51f32, 510.]) => of(&[2], &[26u8, 255]), of(&[], &[2f32]), of(&[], &[0u8]));
        gives!("DynamicQuantizeLinear" [] of(&[2], &[0f32, 0.]) => of(&[2], &[0u8, 0]), of(&[], &[1f32]), of(&[], &[0u8]));
        gives!("DequantizeLinear" [] of(&[3], &[0u8, 129, 255]), of(&[], &[0.5f32]), of(&[], &[129u8]) => of(&[3], &[-64.5f32, 0., 63.]));
        // (the weights turned, as Build::flat leaves them: a row for each output; both zero points at work)
        let w = of(&[3, 2], &[1i8, -1, 2, 0, -128, 127]);
        gives!("MatMulInteger" [] of(&[2, 2], &[1u8, 2, 3, 4]), w.clone(), of(&[], &[1u8]), of(&[], &[1i8]) => of(&[2, 3], &[-2i32, -1, 126, -6, -1, 120]));
        fails!("MatMulInteger" [] of(&[2, 3], &[0u8; 6]), w.clone(), of(&[], &[1u8]), of(&[], &[1i8]));
        fails!("MatMulInteger" [] of(&[2, 2], &[0f32; 4]), w, of(&[], &[1u8]), of(&[], &[1i8]));
        let (x, w) = (of(&[1, 2, 5], &[1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10]), of(&[2, 2, 2], &[1i8, 0, 0, 1, -1, 2, 3, 0]));
        gives!("ConvInteger" [list("strides", &[2]), list("kernel_shape", &[2]), list("pads", &[0, 0])] x.clone(), w.clone(), of(&[], &[1u8]), of(&[], &[0i8]) => of(&[1, 2, 2], &[6i32, 10, 17, 25]));
        fails!("ConvInteger" [list("pads", &[1, 1])] x.clone(), w.clone(), of(&[], &[1u8]), of(&[], &[0i8]));
        fails!("ConvInteger" [] of(&[1, 2, 1], &[1u8, 2]), w, of(&[], &[1u8]), of(&[], &[0i8])); // (a sound shorter than the filter)
    }

    #[test]
    fn products() {
        // (lengths past and short of the thirty-twos, shared out among threads: the same as one sum after another)
        let (m, k, n) = (701, 127, 101);
        let mut s = 1u32;
        let mut next = || { s = s.wrapping_mul(1664525).wrapping_add(1013904223); s >> 24 };
        let (x, w): (Vec<u8>, Vec<i8>) = ((0..m * k).map(|_| next() as u8).collect(), (0..n * k).map(|_| next() as u8 as i8).collect());
        let want: Vec<i32> = (0..m * n).map(|j| (0..k).map(|c| (x[j / n * k + c] as i32 - 3) * (w[j % n * k + c] as i32 + 5)).sum()).collect();
        assert_eq!(run("MatMulInteger", vec![], &[of(&[m, k], &x), of(&[n, k], &w), of(&[], &[3u8]), of(&[], &[-5i8])], 4), Ok(vec![of(&[m, n], &want)]));
        let turned = pick(&want, 0, &[n, m], &[1, n]);
        assert_eq!(run("ConvInteger", vec![list("strides", &[k as i64])], &[of(&[1, 1, m * k], &x), of(&[n, 1, k], &w), of(&[], &[3u8]), of(&[], &[-5i8])], 4), Ok(vec![of(&[1, n, m], &turned)]));
        let (a, b): (Vec<f32>, Vec<f32>) = (x.iter().map(|&v| v as f32 - 3.).collect(), pick(&w, 0, &[k, n], &[1, k]).iter().map(|&v| v as f32 + 5.).collect());
        assert_eq!(run("MatMul", vec![], &[of(&[m, k], &a), of(&[k, n], &b)], 4), Ok(vec![of(&[m, n], &want.iter().map(|&v| v as f32).collect::<Vec<_>>())]));
        // (tables of a product broadcast)
        gives!("MatMul" [] of(&[2, 1, 1, 2], &[1f32, 2., 3., 4.]), of(&[3, 2, 1], &[1f32, 0., 0., 1., 1., 1.]) => of(&[2, 3, 1, 1], &[1f32, 2., 3., 3., 4., 7.]));
        fails!("MatMul" [] of(&[2, 2], &[0f32; 4]), of(&[3, 2], &[0f32; 6]));
    }

    #[test]
    fn plain_ones() {
        gives!("Add" [] of(&[2, 1, 2], &[1f32, 2., 3., 4.]), of(&[3, 1], &[10f32, 20., 30.]) => of(&[2, 3, 2], &[11f32, 12., 21., 22., 31., 32., 13., 14., 23., 24., 33., 34.]));
        gives!("Add" [] of(&[], &[3i64]), of(&[2], &[1i64, -1]) => of(&[2], &[4i64, 2]));
        gives!("Sub" [] of(&[2], &[3f32, 4.]), of(&[1], &[1f32]) => of(&[2], &[2f32, 3.]));
        gives!("Mul" [] of(&[2, 2], &[1f32, 2., 3., 4.]), of(&[2, 2], &[1f32, 0., 2., -1.]) => of(&[2, 2], &[1f32, 0., 6., -4.]));
        gives!("Div" [] of(&[], &[1f32]), of(&[2], &[4f32, 2.]) => of(&[2], &[0.25f32, 0.5]));
        gives!("Pow" [] of(&[2], &[3f32, -2.]), of(&[], &[2f32]) => of(&[2], &[9f32, 4.]));
        gives!("Equal" [] of(&[3], &[1i64, 2, 3]), of(&[1], &[2i64]) => of(&[3], &[false, true, false]));
        gives!("Greater" [] of(&[3], &[1i64, 2, 3]), of(&[1], &[2i64]) => of(&[3], &[false, false, true]));
        gives!("Where" [] of(&[2, 1], &[true, false]), of(&[1, 2], &[1i64, 2]), of(&[], &[9i64]) => of(&[2, 2], &[1i64, 2, 9, 9]));
        gives!("Neg" [] of(&[2], &[1f32, -2.]) => of(&[2], &[-1f32, 2.]));
        gives!("Sqrt" [] of(&[1], &[9f32]) => of(&[1], &[3f32]));
        gives!("Cast" [num("to", 1)] of(&[2], &[-7i64, 9]) => of(&[2], &[-7f32, 9.]));
        gives!("Cast" [num("to", 1)] of(&[2], &[true, false]) => of(&[2], &[1f32, 0.]));
        gives!("ReduceMean" [list("axes", &[-1])] of(&[2, 2], &[1f32, 2., 5., 7.]) => of(&[2, 1], &[1.5f32, 6.]));
        gives!("ReduceMean" [list("axes", &[-1]), num("keepdims", 0)] of(&[2, 2], &[1f32, 2., 5., 7.]) => of(&[2], &[1.5f32, 6.]));
        gives!("ConstantOfShape" [Attr { name: "value".into(), kind: 4, t: Some(of(&[1], &[2.5f32])), ..Default::default() }] of(&[2], &[1i64, 2]) => of(&[1, 2], &[2.5f32, 2.5]));
        fails!("Cast" [num("to", 7)] of(&[1], &[1f32]));
        fails!("Add" [] of(&[2], &[1f32, 2.]), of(&[3], &[1f32, 2., 3.]));
        fails!("Add" [] of(&[1], &[1f32]), of(&[1], &[1i64]));
        fails!("Add" [num("axis", 1)] of(&[1], &[1f32]), of(&[1], &[1f32]));
        fails!("Neg" [] of(&[1], &[1f32]), of(&[1], &[1f32]));
        fails!("Relu" [] of(&[1], &[1f32]));
        fails!("ConstantOfShape" [Attr { name: "value".into(), kind: 4, t: Some(of(&[1], &[0f32])), ..Default::default() }] of(&[2], &[1i64 << 40, 1 << 40]));
    }

    #[test]
    fn shapes() {
        let x = of(&[2, 4], &[1i64, 2, 3, 4, 5, 6, 7, 8]);
        let ax = |v: &[i64]| of(&[v.len()], v);
        gives!("Slice" [] x.clone(), ax(&[-3]), ax(&[i64::MAX]), ax(&[-1]), ax(&[2]) => of(&[2, 2], &[2i64, 4, 6, 8]));
        gives!("Slice" [] x.clone(), ax(&[1, i64::MIN]), ax(&[9, -2]) => of(&[1, 2], &[5i64, 6]));
        gives!("Slice" [] x.clone(), ax(&[7]), ax(&[9]), ax(&[1]) => of::<i64>(&[2, 0], &[]));
        fails!("Slice" [] x.clone(), ax(&[3]), ax(&[0]), ax(&[1]), ax(&[-1]));
        gives!("Transpose" [] x.clone() => of(&[4, 2], &[1i64, 5, 2, 6, 3, 7, 4, 8]));
        gives!("Transpose" [list("perm", &[0, 2, 1])] of(&[1, 2, 2], &[1f32, 2., 3., 4.]) => of(&[1, 2, 2], &[1f32, 3., 2., 4.]));
        fails!("Transpose" [list("perm", &[0, 0])] x.clone());
        gives!("Gather" [num("axis", 0)] of(&[3, 2], &[1u8, 2, 3, 4, 5, 6]), of(&[1, 2], &[-1i64, 0]) => of(&[1, 2, 2], &[5u8, 6, 1, 2]));
        gives!("Gather" [num("axis", -1)] x.clone(), of(&[], &[1i64]) => of(&[2], &[2i64, 6]));
        fails!("Gather" [] x.clone(), of(&[], &[2i64]));
        gives!("Concat" [num("axis", -1)] of(&[2, 1], &[1f32, 2.]), of(&[2, 2], &[3f32, 4., 5., 6.]) => of(&[2, 3], &[1f32, 3., 4., 2., 5., 6.]));
        fails!("Concat" [num("axis", 0)] of(&[2, 1], &[1f32, 2.]), of(&[2, 2], &[3f32, 4., 5., 6.]));
        gives!("Reshape" [] x.clone(), ax(&[0, 2, -1]) => of(&[2, 2, 2], &[1i64, 2, 3, 4, 5, 6, 7, 8]));
        fails!("Reshape" [] x.clone(), ax(&[-1, -1]));
        fails!("Reshape" [] x.clone(), ax(&[3, -1]));
        gives!("Unsqueeze" [] of(&[2], &[1f32, 2.]), ax(&[-1, 0]) => of(&[1, 2, 1], &[1f32, 2.]));
        fails!("Unsqueeze" [] of(&[2], &[1f32, 2.]), ax(&[0, 0]));
        gives!("Expand" [] of(&[2, 1], &[1f32, 2.]), ax(&[2, 1, 3]) => of(&[2, 2, 3], &[1f32, 1., 1., 2., 2., 2., 1., 1., 1., 2., 2., 2.]));
        gives!("Shape" [] of(&[3, 0], &[0f32; 0]) => of(&[2], &[3i64, 0]));
        gives!("Range" [] of(&[], &[5i64]), of(&[], &[0i64]), of(&[], &[-2i64]) => of(&[3], &[5i64, 3, 1]));
        gives!("Range" [] of(&[], &[3i64]), of(&[], &[3i64]), of(&[], &[1i64]) => of::<i64>(&[0], &[]));
        fails!("Range" [] of(&[], &[0i64]), of(&[], &[i64::MAX]), of(&[], &[1i64]));
        fails!("Range" [] of(&[], &[0i64]), of(&[], &[3i64]), of(&[], &[0i64]));
        gives!("Trilu" [num("upper", 1)] of(&[2, 3], &[1f32; 6]), of(&[], &[1i64]) => of(&[2, 3], &[0f32, 1., 1., 0., 0., 1.]));
        gives!("Trilu" [num("upper", 0)] of(&[2, 3], &[1f32; 6]) => of(&[2, 3], &[1f32, 0., 0., 1., 1., 0.]));
    }

    #[test]
    fn curves() {
        let near = |name: &str, attrs: Vec<Attr>, i: &[T], want: &[f64]| {
            let out = run(name, attrs, i, 1).unwrap().remove(0);
            for (o, w) in out.floats().unwrap().iter().zip(want) {
                assert!((*o as f64 - w).abs() <= 3e-7 * w.abs().max(1.), "{name}: {o}, not {w}");
            }
            assert_eq!(out.data.len(), want.len());
        };
        let v: Vec<f32> = (-2000..=2000).map(|i| i as f32 / 100.).collect();
        let by = |f: fn(f64) -> f64| v.iter().map(|&x| f(x as f64)).collect::<Vec<_>>();
        near("Tanh", vec![], &[of(&[4001], &v)], &by(f64::tanh));
        near("Sigmoid", vec![], &[of(&[4001], &v)], &by(|x| 1. / (1. + (-x).exp())));
        near("Sin", vec![], &[of(&[4001], &v)], &by(f64::sin));
        near("Cos", vec![], &[of(&[4001], &v)], &by(f64::cos));
        near("Erf", vec![], &[of(&[7], &[0f32, 0.5, -0.5, 1., -2., 3., 9.])], &[0., 0.520499878, -0.520499878, 0.842700793, -0.995322265, 0.999977910, 1.]);
        near("Softmax", vec![num("axis", -1)], &[of(&[2, 2], &[0f32, 3f32.ln(), 700., -700.])], &[0.25, 0.75, 1., 0.]);
        near("InstanceNormalization", vec![], &[of(&[1, 1, 4], &[1f32, 2., 3., 4.]), of(&[1], &[2f32]), of(&[1], &[1f32])], &[-1.5, -0.5, 0.5, 1.5].map(|d| d / 1.25001f64.sqrt() * 2. + 1.));
    }

    // protobuf written: a message's field of bytes, one of a number
    fn put(n: u8, b: &[u8]) -> Vec<u8> {
        [&[n << 3 | 2, b.len() as u8 | 128, (b.len() >> 7) as u8][..], b].concat()
    }
    fn node(op: &str, ins: &[&str], outs: &[&str], attrs: &[Vec<u8>]) -> Vec<u8> {
        let names = |n: u8, v: &[&str]| v.iter().flat_map(|s| put(n, s.as_bytes())).collect::<Vec<_>>();
        put(1, &[names(1, ins), names(2, outs), put(4, op.as_bytes()), attrs.iter().flat_map(|a| put(5, a)).collect()].concat())
    }
    fn fixed(name: &str, kind: u8, dims: &[u8], raw: &[u8]) -> Vec<u8> {
        put(5, &[dims.iter().flat_map(|&d| [1 << 3, d]).collect(), vec![2 << 3, kind], put(8, name.as_bytes()), put(9, raw)].concat())
    }
    fn port(n: u8, name: &str, dims: &[u8]) -> Vec<u8> {
        let shape: Vec<u8> = dims.iter().flat_map(|&d| put(1, &[1 << 3, d])).collect();
        put(n, &[put(1, name.as_bytes()), put(2, &put(1, &put(2, &shape)))].concat())
    }
    // a net of the files' own making: a quantized product, then by c one side or the other — the second its own words' table's
    fn net() -> Vec<u8> {
        let yes = [node("Mul", &["pf", "s"], &["a"], &[]), port(12, "a", &[])].concat();
        let no = [node("Transpose", &["t"], &["tt"], &[]), node("DequantizeLinear", &["tt", "by", "tz"], &["tf"], &[]), node("MatMul", &["pf", "tf"], &["b"], &[]), port(12, "b", &[])].concat();
        let side = |name: &str, g: &[u8]| [put(1, name.as_bytes()), put(6, g), vec![160, 1, 5]].concat();
        let to = [put(1, b"to"), vec![3 << 3, 1, 160, 1, 2]].concat();
        let graph = [
            node("DynamicQuantizeLinear", &["x"], &["q", "s", "z"], &[]),
            node("MatMulInteger", &["q", "w", "z", "wz"], &["p"], &[]),
            node("Cast", &["p"], &["pf"], &[to]),
            node("If", &["c"], &["y"], &[side("then_branch", &yes), side("else_branch", &no)]),
            fixed("w", 3, &[3, 2], &[1, 2, 3, 4, 5, 6]),
            fixed("wz", 3, &[], &[0]),
            fixed("t", 2, &[4, 2], &[129, 129, 130, 129, 129, 130, 131, 127]),
            fixed("by", 1, &[], &0.5f32.to_le_bytes()),
            fixed("tz", 2, &[], &[129]),
            port(11, "x", &[1, 3]),
            port(11, "c", &[1]),
            port(12, "y", &[]),
            port(12, "pf", &[]),
        ];
        [put(7, &graph.concat()), put(8, &[2 << 3, 14])].concat()
    }

    #[test]
    fn whole() {
        let b = net();
        let net = Net::read(&b[..], b.len() as u64).unwrap();
        assert_eq!(net.inputs(), [("x".to_string(), vec![1, 3]), ("c".to_string(), vec![1])]);
        let x = ("x", of(&[1, 3], &[-1f32, 0., 4.]));
        let go = |c: bool, want: &[&str]| net.run(&[x.clone(), ("c", T::b([1], vec![c]))], want).unwrap();
        assert_eq!(go(true, &["y"]), [of(&[1, 2], &[19f32, 22.])]);
        assert_eq!(go(false, &["pf", "y"]), [of(&[1, 2], &[969f32, 1122.]), of(&[1, 4], &[0f32, 484.5, 561., -153.])]);
        // (the table's never unpacked; and what a wanted output doesn't need may be missing)
        assert!(net.graph.nodes.iter().any(|n| n.sides.iter().any(|s| s[0].nodes.iter().any(|n| n.op == Op::Words))));
        assert_eq!(net.run(&[x.clone()], &["pf"]), Ok(vec![of(&[1, 2], &[969f32, 1122.])]));
        for (ins, want) in [(vec![x.clone()], "y"), (vec![("X", x.1.clone())], "pf"), (vec![x.clone()], "Y"), (vec![("x", of(&[1, 3], &[1i64, 2, 3]))], "pf"), (vec![("x", of(&[1, 4], &[1f32, 2., 3.]))], "pf"), (vec![("x", of(&[1, 2], &[1f32, 2.]))], "pf")] {
            assert!(net.run(&ins, &[want]).is_err(), "{ins:?} {want}");
        }
    }

    #[test]
    fn broken() {
        let b = net();
        for n in 0..b.len() {
            assert!(Net::read(&b[..n], n as u64).is_err(), "cut at {n}");
            assert!(Net::read(&b[..n], b.len() as u64).is_err(), "cut at {n}, and said to be whole");
        }
        // (every bit of it the other way, one at a time, and every byte at its largest: an Err or an answer, never a panic)
        for at in 0..b.len() * 9 {
            let mut b = b.clone();
            b[at / 9] = if at % 9 == 8 { 255 } else { b[at / 9] ^ 1 << (at % 9) };
            if let Ok(net) = Net::read(&b[..], b.len() as u64) {
                for c in [false, true] {
                    let _ = net.run(&[("x", of(&[1, 3], &[-1f32, 0., 4.])), ("c", T::b([1], vec![c]))], &["y", "pf"]);
                }
            }
        }
    }

    // The real nets on real recordings: NETHERFLOW_VOICE_FILES is a folder with the packs (tiny, base) and 16 kHz 16-bit
    // mono WAVs, each named by the words said in it
    #[test]
    #[ignore]
    fn real() {
        let dir = std::path::PathBuf::from(std::env::var("NETHERFLOW_VOICE_FILES").expect("NETHERFLOW_VOICE_FILES isn't set"));
        let wavs: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "wav")).collect();
        assert!(!wavs.is_empty(), "no recordings in {dir:?}");
        for (pack, wav) in ["tiny", "base"].iter().flat_map(|p| wavs.iter().map(move |w| (p, w))) {
            let load = |n: &str| Net::load(&dir.join(pack).join(n)).unwrap();
            let (enc, dec) = (load("encoder_model_int8.onnx"), load("decoder_model_merged_int8.onnx"));
            let b = std::fs::read(wav).unwrap();
            let at = b.windows(4).position(|w| w == b"data").unwrap() + 8;
            let x: Vec<f32> = b[at..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.).collect();
            let hidden = enc.run(&[("input_values", T::f([1, x.len()], x))], &["last_hidden_state"]).unwrap().remove(0);
            let names: Vec<&String> = dec.inputs().iter().map(|i| &i.0).filter(|n| n.starts_with("past")).collect();
            let head = dec.inputs().iter().find(|i| &i.0 == names[0]).unwrap().1[3] as usize;
            let mut past = vec![T::f([1, 8, 1, head], vec![0.; 8 * head]); names.len()];
            let mut ids = vec![1usize];
            while *ids.last().unwrap() != 2 && ids.len() < 60 {
                let first = ids.len() == 1;
                let mut ins = vec![("input_ids", T::i([1, 1], vec![ids[ids.len() - 1] as i64])), ("encoder_hidden_states", hidden.clone()), ("use_cache_branch", T::b([1], vec![!first]))];
                ins.extend(names.iter().zip(&past).map(|(n, t)| (n.as_str(), t.clone())));
                // (the sound's own part of the past is worked out by the first step alone)
                let new: Vec<usize> = (0..names.len()).filter(|&i| first || names[i].contains(".decoder.")).collect();
                let give: Vec<String> = new.iter().map(|&i| names[i].replace("past_key_values", "present")).collect();
                let mut out = dec.run(&ins, &["logits"].into_iter().chain(give.iter().map(|s| s.as_str())).collect::<Vec<_>>()).unwrap();
                new.iter().rev().for_each(|&i| past[i] = out.pop().unwrap());
                let row = &out[0].floats().unwrap()[..32000];
                ids.push((0..row.len()).max_by(|&a, &b| row[a].total_cmp(&row[b])).unwrap());
            }
            let vocab = std::fs::read_to_string(dir.join(pack).join("tokenizer.json")).unwrap();
            let vocab = &vocab[vocab.find("\"vocab\"").unwrap()..];
            let piece = |id: &usize| vocab[..vocab.find(&format!("\": {id},")).unwrap()].rsplit('"').next().unwrap();
            let words = |s: &str| s.replace('▁', " ").to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
            let heard = ids[1..].iter().filter(|&&i| i != 2).map(piece).collect::<String>();
            assert_eq!(words(&heard), words(wav.file_stem().unwrap().to_str().unwrap()), "{pack}");
        }
    }
}
