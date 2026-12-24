// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Opus in an Ogg file (.opus) on Windows: Symphonia reads the Ogg (lib.rs's ogg) but has no Opus decoder — Windows' own
// decodes it (Media Foundation's "Microsoft Opus Audio Decoder MFT", the one WebM's Opus plays through), given the
// file's packets one by one, described to it as Windows' own WebM reader describes Opus.
use std::mem::ManuallyDrop;
use windows::Win32::Media::MediaFoundation::*;

fn e(x: windows::core::Error) -> String {
    x.message().to_string()
}

pub struct Opus {
    t: IMFTransform,
    ch: usize,
    own: bool, // (it makes the samples it answers in itself)
    size: u32,
}

impl Opus {
    /// head: the file's OpusHead (its channels, its lead-in, its gain), as the WebM reader gives it to the decoder.
    pub fn new(head: &[u8]) -> Result<Self, String> {
        if !(1..=2).contains(&head[9]) {
            return Err("Opus in more than two channels".into());
        }
        unsafe {
            MFStartup(0x0002_0070, 0).map_err(e)?; // (MF_VERSION, MFSTARTUP_FULL)
            let info = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Audio, guidSubtype: MFAudioFormat_Opus };
            let (mut arr, mut n): (*mut Option<IMFActivate>, u32) = (std::ptr::null_mut(), 0);
            MFTEnumEx(MFT_CATEGORY_AUDIO_DECODER, MFT_ENUM_FLAG_SYNCMFT | MFT_ENUM_FLAG_LOCALMFT | MFT_ENUM_FLAG_SORTANDFILTER, Some(&info), None, &mut arr, &mut n).map_err(e)?;
            let found: Vec<IMFActivate> = (0..n as usize).filter_map(|i| std::ptr::read(arr.add(i))).collect();
            if !arr.is_null() {
                windows::Win32::System::Com::CoTaskMemFree(Some(arr as _));
            }
            let t: IMFTransform = found.first().ok_or("no Opus decoder in this Windows")?.ActivateObject().map_err(e)?;
            let mt = MFCreateMediaType().map_err(e)?;
            mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio).map_err(e)?;
            mt.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Opus).map_err(e)?;
            mt.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, 48000).map_err(e)?;
            mt.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, head[9] as u32).map_err(e)?;
            mt.SetBlob(&MF_MT_USER_DATA, head).map_err(e)?;
            t.SetInputType(0, &mt, 0).map_err(e)?;
            let mut o = Self { t, ch: head[9] as usize, own: false, size: 0 };
            o.floats()?;
            let _ = o.t.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0);
            Ok(o)
        }
    }

    // its answer asked for as floats (again when it says its form has changed)
    unsafe fn floats(&mut self) -> Result<(), String> {
        let mut k = 0;
        loop {
            let o = self.t.GetOutputAvailableType(0, k).map_err(e)?; // (past the last: an error, said as it is)
            if o.GetGUID(&MF_MT_SUBTYPE).map_err(e)? == MFAudioFormat_Float {
                self.t.SetOutputType(0, &o, 0).map_err(e)?;
                self.ch = o.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS).map_err(e)?.max(1) as usize;
                let si = self.t.GetOutputStreamInfo(0).map_err(e)?;
                self.own = si.dwFlags & (MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 | MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES.0) as u32 != 0;
                self.size = si.cbSize.max(5760 * 4 * self.ch as u32); // (120 ms: the most a packet holds)
                return Ok(());
            }
            k += 1;
        }
    }

    /// A packet's sound, stereo at 48 kHz (maybe none yet: the decoder keeps a little).
    pub fn decode(&mut self, data: &[u8]) -> Result<Vec<[f32; 2]>, String> {
        let mut out = Vec::new();
        unsafe {
            let b = MFCreateMemoryBuffer(data.len().max(1) as u32).map_err(e)?;
            let mut p = std::ptr::null_mut();
            b.Lock(&mut p, None, None).map_err(e)?;
            std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
            b.Unlock().map_err(e)?;
            b.SetCurrentLength(data.len() as u32).map_err(e)?;
            let s = MFCreateSample().map_err(e)?;
            s.AddBuffer(&b).map_err(e)?;
            self.t.ProcessInput(0, &s, 0).map_err(e)?;
            loop {
                let mine = if self.own {
                    None
                } else {
                    let s = MFCreateSample().map_err(e)?;
                    s.AddBuffer(&MFCreateMemoryBuffer(self.size).map_err(e)?).map_err(e)?;
                    Some(s)
                };
                let mut db = [MFT_OUTPUT_DATA_BUFFER { dwStreamID: 0, pSample: ManuallyDrop::new(mine), dwStatus: 0, pEvents: ManuallyDrop::new(None) }];
                let mut status = 0;
                let r = self.t.ProcessOutput(0, &mut db, &mut status);
                let [d] = db;
                drop(ManuallyDrop::into_inner(d.pEvents));
                let got = ManuallyDrop::into_inner(d.pSample);
                match r {
                    Ok(()) => {
                        let Some(s) = got else { return Ok(out) };
                        let buf = s.ConvertToContiguousBuffer().map_err(e)?;
                        let (mut p, mut len) = (std::ptr::null_mut(), 0u32);
                        buf.Lock(&mut p, None, Some(&mut len)).map_err(e)?;
                        let f = std::slice::from_raw_parts(p as *const f32, len as usize / 4);
                        out.extend(f.chunks_exact(self.ch).map(|c| [c[0], c[self.ch.min(2) - 1]]));
                        buf.Unlock().map_err(e)?;
                    }
                    Err(x) if x.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(out),
                    Err(x) if x.code() == MF_E_TRANSFORM_STREAM_CHANGE => self.floats()?,
                    Err(x) => return Err(e(x)),
                }
            }
        }
    }

    /// After a seek: what it held of before, let go.
    pub fn reset(&mut self) {
        unsafe {
            let _ = self.t.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0);
        }
    }
}
