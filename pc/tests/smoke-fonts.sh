# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The fonts part's runs (read in by smoke.sh: they use its go, $T, $NET and the stand-in it started — tests/standin_fonts.py
# answers for the Hindi song's lyrics: a line in each script, three seconds apart).
# Settings › Lyrics font: Vogue picked (drawn by Classic, as every look but Scroll does, the one a fresh app starts with:
# its letters are the app's own, easy to read)
go "set:Lyrics animation=Classic,set:Lyrics font=Vogue,look" 2.5 'fonts Vogue |'
# (started again: still Vogue) the Hindi song: its Tamil line (Odia before it, Telugu after), its Urdu one (Arabic
# before it), its English-and-Hindi one — each script drawn in a face of Vogue's moods, and in all that time no other
# pair than Vogue opened. (The log writes a word's joined marks as \u{…}: the lines are matched up to the first.)
go "look,find:नया गीत,look,look,look,result:0,look,look,look,look,look,seek:0.185,look,look,seek:0.365,look,look,seek:0.395,look,look" 10.5 \
    'fonts Vogue |' 'line 5 "என' 'orya taml telu' 'line 11 "میرا دل گاتا ہے"' 'arab urdu | pairs 1 |' 'line 12 "Hello द'
# Settings in full: the row's 32 choices, each in its own pair (their faces opened apart from the drawing); Poster again
go "settings,set:Settings=Advanced,look,look,look,set:Lyrics font=Poster,look" 4.5 '| pairs 32 |' 'fonts Poster |'
# Your own font: a Windows font chosen (the test's "file:", what Windows' box gives) — kept in the profile's fonts folder,
# in use; a file that isn't a font, or has no letters, refused and not kept
go "set:Lyrics font=file:C:/Windows/Fonts/segoepr.ttf,look,set:Lyrics font=file:C:/Windows/Fonts/marlett.ttf,look" 3 'fonts own:segoepr.ttf |'
[ -f "$T/p/fonts/segoepr.ttf" ] && [ ! -f "$T/p/fonts/marlett.ttf" ] || { echo "FAILED, run $n: the font wasn't kept, or the refused one was"; ls "$T/p/fonts"; exit 1; }
# (started again: still yours) the Hindi song: its Hindi line drawn in Poster's moods' face, the lyrics in yours
go "look,find:नया गीत,look,look,look,result:0,look,look,look,look,look,look,look" 8 'fonts own:segoepr.ttf |' 'scripts deva'
# taken off: Poster again, the file gone; its value kept elsewhere (a preset, sync) where the file isn't: Poster
go "settings,set:Settings=Advanced,look,set:Lyrics font=Remove this font,look" 3 'fonts Poster |'
[ ! -f "$T/p/fonts/segoepr.ttf" ] || { echo "FAILED, run $n: the font's file is still there"; exit 1; }
go "set:Lyrics font=own:segoepr.ttf,look" 2.5 'fonts Poster |'
