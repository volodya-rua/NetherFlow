// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The licence texts About's links open (the app's own licenses/ folder, each file as it is there: assets/about/licenses),
// built into the app by their files' names. A new one: its file there, and its name here.
macro_rules! texts {
    ($($name:literal),* $(,)?) => { &[("crates.txt", CRATES), $(($name, include_str!(concat!("../../assets/about/licenses/", $name)))),*] };
}

// "crates.txt": the Rust crates built into this platform's app, with their licences' texts (tools/credits.py makes a
// file a platform; a platform with none has no build yet)
#[cfg(windows)]
const CRATES: &str = include_str!("../../assets/about/licenses/crates-windows.txt");
#[cfg(target_os = "linux")]
const CRATES: &str = include_str!("../../assets/about/licenses/crates-linux.txt");
#[cfg(target_os = "android")]
const CRATES: &str = include_str!("../../assets/about/licenses/crates-android.txt");

pub const TEXTS: &[(&str, &str)] = texts![
    "AbrilFatface-OFL.txt", "AkayaKanadaka-OFL.txt", "AkayaTelivigala-OFL.txt", "Akshar-OFL.txt", "Alkatra-OFL.txt", "Amiri-OFL.txt", "AnekBangla-OFL.txt", "AnekDevanagari-OFL.txt",
    "AnekGujarati-OFL.txt", "AnekGurmukhi-OFL.txt", "AnekKannada-OFL.txt", "AnekMalayalam-OFL.txt", "AnekTamil-OFL.txt", "AnekTelugu-OFL.txt", "Anton-OFL.txt", "Anybody-OFL.txt",
    "Apache-2.0.txt", "ArefRuqaa-OFL.txt", "Arima-OFL.txt", "BagelFatOne-OFL.txt", "Baloo2-OFL.txt", "BalooBhai2-OFL.txt", "BalooBhaijaan2-OFL.txt", "BalooChettan2-OFL.txt",
    "BalooDa2-OFL.txt", "BalooPaaji2-OFL.txt", "BalooTamma2-OFL.txt", "BalooTammudu2-OFL.txt", "BalooThambi2-OFL.txt", "Bangers-OFL.txt", "BlackOpsOne-OFL.txt", "Blaka-OFL.txt",
    "BungeeSpice-OFL.txt", "ChakraPetch-OFL.txt", "Chilanka-OFL.txt", "Chromium-BSD-3-Clause.txt", "Cinzel-OFL.txt", "ClimateCrisis-OFL.txt", "Coiny-OFL.txt", "Corinthia-OFL.txt",
    "CormorantGaramond-OFL.txt", "DMSerifDisplay-OFL.txt", "Doto-OFL.txt", "Farsan-OFL.txt", "FluentEmoji-MIT.txt", "Foldit-OFL.txt", "Fraunces-OFL.txt",
    "Galada-OFL.txt", "Gayathri-OFL.txt", "Handjet-OFL.txt", "HashWithoutSine-MIT.txt", "IMFellEnglish-OFL.txt", "InstrumentSerif-OFL.txt", "Inter-OFL.txt", "Jaini-OFL.txt", "Kalam-OFL.txt",
    "KalniaGlaze-OFL.txt", "KaushanScript-OFL.txt", "Kavivanar-OFL.txt", "KumarOne-OFL.txt", "LakkiReddy-OFL.txt", "Lalezar-OFL.txt", "Langar-OFL.txt", "LibreBodoni-OFL.txt",
    "Limelight-OFL.txt", "Manjari-OFL.txt", "Marhey-OFL.txt", "MartianMono-OFL.txt", "Mina-OFL.txt", "Modak-OFL.txt", "Mogra-OFL.txt", "Monoton-OFL.txt", "Moonshine-MIT.txt", "Nabla-OFL.txt",
    "NetherFlow-GPL-3.0.txt", "NetherFlow-NOTICE.txt", "Nosifer-OFL.txt", "NotoKufiArabic-OFL.txt", "NotoNastaliqUrdu-OFL.txt", "NotoSansTelugu-OFL.txt", "NotoSerifBengali-OFL.txt",
    "NotoSerifGujarati-OFL.txt", "NotoSerifGurmukhi-OFL.txt", "NotoSerifKannada-OFL.txt", "NotoSerifMalayalam-OFL.txt", "NotoSerifTamil-OFL.txt", "NotoSerifTelugu-OFL.txt", "Oi-OFL.txt",
    "Orbitron-OFL.txt", "Pacifico-OFL.txt", "PermanentMarker-Apache-2.0.txt", "PirataOne-OFL.txt", "PlayfairDisplay-OFL.txt", "PoiretOne-OFL.txt", "PressStart2P-OFL.txt", "Rakkas-OFL.txt",
    "Rasa-OFL.txt", "ReemKufi-OFL.txt", "RozhaOne-OFL.txt", "RubikGlitch-OFL.txt", "RubikVinyl-OFL.txt", "SCNet-MIT.txt", "Sancreek-OFL.txt", "Sarpanch-OFL.txt",
    "SedgwickAveDisplay-OFL.txt", "ShantellSans-OFL.txt", "Shrikhand-OFL.txt", "SourGummy-OFL.txt", "StarNest-MIT.txt", "SpaceMono-OFL.txt", "SpecialElite-Apache-2.0.txt", "Spleeter-MIT.txt", "Tillana-OFL.txt",
    "TiltNeon-OFL.txt", "TiltPrism-OFL.txt", "TiroBangla-OFL.txt", "TiroDevanagariHindi-OFL.txt", "TiroGurmukhi-OFL.txt", "TiroKannada-OFL.txt", "TiroTamil-OFL.txt", "TiroTelugu-OFL.txt",
    "Unbounded-OFL.txt", "VT323-OFL.txt", "Whisper-MIT.txt", "XanhMono-OFL.txt", "Yellowtail-Apache-2.0.txt", "three.js-MIT.txt",
];

// the crates' list built in is this platform's own
#[test]
fn crates_are_this_platforms() {
    assert!(CRATES.starts_with(if cfg!(windows) { "NetherFlow for Windows:" } else { "NetherFlow for Linux:" }));
}
