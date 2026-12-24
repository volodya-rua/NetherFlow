// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
import com.android.tools.profgen.*;
import java.io.*;
// Prof <baseline.prof> <baseline.profm> <out>: the build's start list, written as Android 12 and later keep one (ready.sh)
public class Prof {
    public static void main(String[] a) throws Exception {
        ArtProfile p, m;
        try (InputStream i = new FileInputStream(a[0])) { p = ArtProfileKt.ArtProfile(i); }
        try (InputStream i = new FileInputStream(a[1])) { m = ArtProfileKt.ArtProfile(i); }
        ArtProfile q = p.addMetadata(m, MetadataVersion.V_002);
        try (OutputStream o = new FileOutputStream(a[2])) { q.save(o, ArtProfileSerializer.V0_1_5_S); }
    }
}
