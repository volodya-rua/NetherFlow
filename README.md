<p align="center">
  <a href="https://volodya-rua.github.io/NetherFlow/"><img src="docs/media/hero.webp" width="100%" alt="NetherFlow: turn silence into song. Free and open source"></a>
</p>

<p align="center">
  A free, open-source music player for Windows, Linux and Android.<br>
  Full songs, synced lyrics (word by word where the song has them), and backgrounds that move with the music. Podcasts and audiobooks too.<br>
  No account, no ads of its own, no tracking of what you do. Each install is counted once, with nothing about you (untick Count me once to skip it).
</p>

<p align="center">
  <a href="https://github.com/volodya-rua/NetherFlow/releases/latest"><b>Download</b></a> ·
  <a href="https://volodya-rua.github.io/NetherFlow/">Website</a> ·
  <a href="#features">Features</a> ·
  <a href="#compared-with-the-big-three">Comparison</a> ·
  <a href="#building-from-source">Building</a> ·
  <a href="CHANGELOG.md">Changelog</a>
</p>

<p align="center">
  <a href="https://github.com/volodya-rua/NetherFlow/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/volodya-rua/NetherFlow?style=flat-square&label=release&color=ff4a1c&labelColor=1a1210"></a>
  <a href="LICENSE"><img alt="License: GPL v3" src="https://img.shields.io/badge/license-GPL%20v3-f6ede4?style=flat-square&labelColor=1a1210"></a>
</p>

<table>
  <tr>
    <td width="50%" valign="top"><a href="#privacy"><img alt="Installs since 1.6.6" src="https://img.shields.io/endpoint?url=https://netherflow-relay.netherflow.workers.dev/c6&style=flat-square&color=ff4a1c&labelColor=1a1210"></a><br><sub>This count started again with 1.6.6, on 25 December 2026. Counted once per install when NetherFlow's terms are accepted, unless Count me once is unticked. Reinstalls and each device count again, and anyone can send a count, so it's a rough figure.</sub></td>
    <td width="50%" valign="top"><a href="https://github.com/volodya-rua/NetherFlow/releases"><img alt="Total downloads" src="https://img.shields.io/endpoint?url=https://netherflow-relay.netherflow.workers.dev/dl&style=flat-square&color=ff4a1c&labelColor=1a1210"></a><br><sub>Every file downloaded from NetherFlow's GitHub Releases, all versions and platforms, update files included.</sub></td>
  </tr>
</table>

<a id="whats-new"></a>

## What's new in 1.6.11

**Coming from 1.6.5?** The Windows installer and the Linux .deb take the place of 1.6.5, and NetherFlow can bring over
your playlists, likes and settings. If you installed 1.6.5 for all users on Windows, or use a portable copy, remove the
old one yourself. On Android it installs as a new app beside 1.6.5, not as an update of it.

- **Glass, a new theme:** panels, bars and buttons turn to frosted glass over your own background, in the colours behind
  them. Your background, mood and fonts stay as you picked them. It's in the mood menu with the other themes, as Frost,
  Clear or Smoke. On a computer, if you bring your 1.6.5 settings over and Glass was your pick, this one shows in its
  place. A computer without a graphics card keeps the plain look until you turn Background quality On
- **New panels to pick:** Settings has a choice called Panels. Experimental turns the queue, Settings, the mood menu, the
  sound and the other panels into full pages, each with its subject in letters as large as the page. Classic is the look
  they've always had, and the one NetherFlow starts with. Small windows and TVs keep Classic
- **Box buttons:** Settings has a choice called Button shape. Box gives the buttons smooth, rounded corners. Capsule, with
  its round ends, is the one NetherFlow starts with. Some themes have buttons of their own and keep them
- **The words round the play button:** Play button words, in Settings, turns them off. The button then keeps its size under
  the pointer too
- **Where a song plays from:** a small tag on the player says where the sound comes from (YouTube, your own file, a saved
  song, Audius, a podcast, a radio station) and what it is, for example Opus 141 or FLAC 24/96. On phones it's under the
  time. Quality tag, in Settings, turns it off
- **Double tap, on phones:** two quick taps on the song's page skipped ten seconds, or paused it. They now do that only
  with Double tap, in Settings, turned on
- **Boxes that fit** (Frosted background): the boxes behind the player's controls are sized to what's in them, and follow the
  parts you move, size or hide in Layout. Two that come near each other run into one, and part again
- **Lyrics that keep their lines:** on phones, the line being sung keeps its line breaks while the controls hide or come
  back. The next line uses the room there is
- **The song in your phone's island:** on vivo and iQOO phones sold outside China (Android 16 and newer), and on some other
  phones with Android 16's Live Updates, Settings has a choice called Song in the island. Where the phone allows it, it shows
  the song beside the clock or round the camera while other apps are open. On vivo phones sold in China (Android 17 and
  newer) a row in Settings opens vivo's own page, where you let NetherFlow in. We haven't tried it on a vivo or iQOO phone
- **Android, a privacy fix:** in versions before this one, another app on your phone could ask NetherFlow for your liked
  songs, recently played and playlists. Now only Android Auto, Google's assistant and your phone's own system can
- **The player in your phone's notifications:** on Android 13 and newer a new app's notifications stay off until you allow
  them, which can hide the music player too. NetherFlow now asks when the first song starts. If you said no, Settings has
  the way back, on its Player page. Allowing them also lets NetherFlow tell you when a new version is out
- **Voice control:** on phones the mic turns off with Back, a second tap or Stop, and it says what's wrong when it can't hear
  you. On Windows it also picks up a quiet microphone, and if your usual one gives nothing, the one set for calls listens
  too (not when Microsoft's online recognition does the listening). New on Linux, in English, with the voice pack you
  choose to download: in Settings pick Advanced, then get the Voice pack and turn on Mic button
- **Search:** type a well-known song's name alone and the top result is much more often the song itself, with covers and
  remixes under it. A phone starts with its own country's charts and catalogue, as a computer does
- **Covers:** more songs get their cover. A song with no cover found gets a drawn one that says so, in place of an empty
  square
- **Lighter:** a music video behind the lyrics takes less memory on Windows, and what Settings and the mood menu load to
  show the backgrounds is let go once they're closed
- **A new first look:** NetherFlow now starts with the Tide background and the Rise mood. If you liked Smoke or Auto, pick
  it again; other picks stay
- **Tactical and Ops:** pick Pictures under Background to have your own pictures behind these themes. The Ops theme now
  has the day's last light
- **Linux without a graphics card:** the Tide, Glyph and Folds backgrounds draw within seconds. They could stop the app
  for minutes
- **Privacy policy:** it now says that a story picture or clip you make with the Pictures background shows your picture,
  that a Mix with a friend link is usually kept, encrypted, on NetherFlow's relay, that voice control is on Linux too, with
  the voice pack, and that on Windows the microphone set for calls can listen as well. The app asks you to agree once more
- **Follow along:** after the terms, NetherFlow shows its maker's Instagram once. Continue closes it
- **Opening animation:** on computers, the I key doesn't play it any more. About there still has it
- **New in 1.6.10, released 29 December:** the classic sideways view for phones, a dropped radio station back sooner, and
  small fixes
- **New in 1.6.9, released 28 December:** a TV's song on the phone's lock screen, no lyrics, next songs, lists or downloads
  looked up by the app on its own before you accept the terms, and fewer requests
- **New in 1.6.8, released 28 December:** no more 30-second previews, a button for the sounds on the player, lyrics tags
  on Android, and an opening animation you can turn off
- **New in 1.6.7, released 27 December:** quicker everywhere, a new opening, NetherFlow for Android TV and Google TV (in
  its own file, NetherFlow-1.6.11-android-tv.apk), import from more places, and Listen together from Discord (Windows and
  Linux)

The full notes for this release and every earlier one are in the [changelog](CHANGELOG.md).

## Features

### Listening

- **Search anything** (songs, artists, albums) and play it in full. Typos get fixed and suggestions appear as you type.
  Paste a single song's link and it plays
- **Autoplay**: when your list runs out it keeps going with songs like the one playing, in the same language and era,
  and it learns from what you skip, play through and like
- **Radio** from any song or artist, and **Shuffle** for any playlist, your liked songs, an artist or an album, every
  song once
- **Smooth mix**: songs blend into each other like a DJ set, on the beat. Albums play **gapless**, straight from one song
  into the next
- **Explore**: charts, new releases, trending, moods and genres with their playlists, and **Your mix**, **Discover** and a
  mix for **the time of day** (morning, afternoon, evening, late night), **Weekly picks** (new every Monday) and
  **Today's mix**, made from what you play
- **Follow artists**: their new albums and singles show up first in Explore, and you hear when they're out
- **Live radio**: stations from around the world, by name, genre or country
- **Podcasts and audiobooks**: follow shows, pick up where you left off, six speeds from 0.8× to 2×
- **Live concerts from the Internet Archive's Live Music Archive**: free shows, most of them taped by fans
- **Your own songs**: add your song files to playlists, give them a cover, and get their lyrics
- **Equalizer** with presets that can follow each song's style, **headphone correction** for 6,000+ headphones (AutoEQ;
  star the ones you use), and every song at its **original loudness**
- **Volume booster** up to 300% (past 200% it's very loud: go easy on your ears and speakers)
- **Sound tools**: 360 sound, crossfeed for headphones, clarity, loudness at low volume, a night mode, a sleep timer that
  fades the music out, and a line that shows the quality of what's playing
- **Save for offline**: one song, a whole playlist with *Download all*, or podcast episodes and audiobook chapters
- **Your library**: liked songs, playlists and saved albums, with a search inside each playlist
- **Import playlists** from Spotify, Apple Music, YouTube, ListenBrainz or Audius by pasting the link (Spotify's short
  links too), long ones included, and they can keep themselves in step with the original once a day. Playlist files (CSV,
  M3U, PLS, XSPF, JSPF and library XML) and a pasted list of songs work too
- **Your stats**: minutes, plays, streaks, top songs, artists and genres, and a card to share

### Lyrics

<p align="center">
  <img src="docs/media/site/words.webp" width="100%" alt="Word-by-word lyrics in NetherFlow on a phone">
</p>

- **Synced lyrics**, word by word where the song has them, lined up to the recording that's playing, with **27
  animations**: Classic, NFF, Scroll, Lens, Pop, Drift, Wall, Wave, Spiral, Shatter, Fireworks, Swarm, Black Hole,
  Cylinder, Globe, Helix, DNA, Tornado, Ribbon, Orbit, Atom, Tunnel, Cube, Echo, Smear, Glitch and Stretch
- **Extreme lyrics**: the lyrics cut like a music video or a lyric edit, every word landing as it's sung
  <details><summary>59 looks, emoji, and the music video behind it</summary>

  Chat bubbles, shattering glass, holographic foil, a slot machine, liquid filling the letters, label tape, a typewriter,
  decoding, extruded 3D, chrome, neon signs, a turning cube, a split-flap board, graffiti, a collage, karaoke, a strobe
  and more. Mixed (a new look every few words) or one look you pick. On Windows and Android, Microsoft's 3D Fluent emoji
  appear by the words they fit. When the song has an official music video, it can play behind the words.
  </details>
- **Lyrics overlay** (Windows): the line being sung, faint, over your other apps
- **Sing**: karaoke mode, with the voice turned down as far as you like and the lyrics large
- **32 font pairs** for the lyrics (Poster, Vogue, Neon, Arcade, Vinyl, Glitch, Graffiti, Cyber, Wide, Stencil, Bubble,
  Melt, Gothic, Voxel, Hype, Glaze, Foil, Groove, Epic, Disco, Deco, Haunt, Rodeo, Waltz, Brush, Bounce, Varsity,
  Marquee, Gummy, Boom, Letter and Laser), and your own fonts
- **Story clips**: a short video of the song with its lyrics, sized for an Instagram story (on Linux, a picture)

### With your people

<p align="center">
  <img src="docs/media/site/together.webp" width="100%" alt="Listen together in NetherFlow">
</p>

- **Listen together**: up to 30 people hear the same song at the same moment, each on their own phone or PC. Anyone can
  add songs, skip and react. End-to-end encrypted, no account
- **Share playlists with a QR code**: tap Share on any playlist and a friend points their phone camera at it, or send
  the short link and they paste it in NetherFlow's search. The playlist is kept on NetherFlow's relay, encrypted, and
  only people with the link can read it
- **Playlists you make together**: choose *Edit together*, send the link, and everyone with it can add, remove and
  rename, live. End-to-end encrypted, no account
- **Mix with a friend**: your taste and a friend's in one playlist. Send them your link; they open it
- **Sync**: liked songs, playlists, albums, history and stats stay the same on your devices, encrypted, with one code and
  no account
- **Discord status** (Windows and Linux): your song on your Discord profile, with its cover and progress, and a Listen on
  NetherFlow button that lets people ask to listen along. You choose: Accept or Reject

### On every screen

<p align="center">
  <img src="docs/media/site/free.webp" width="100%" alt="NetherFlow on a phone: the record and its beat ring">
</p>

- **Play on a TV or speaker.** It works with Chromecast and other Google Cast devices, and with DLNA TVs and speakers.
  NetherFlow isn't made, certified or endorsed by Google
- **Windows**: a **now-playing island** over your other apps. Click it for the player and its controls, and put it where
  you like or let it melt into a screen edge (Settings › Island position, or Ctrl+Alt+I)
- **Linux**: the same app as a .deb or a .tar.gz, with your song in your desktop's media controls
- **Android**: a home-screen widget, lyrics on the lock screen (and in the notification and on your car's display),
  Wheel mode for the car, and liked songs saving themselves for offline on Wi-Fi
- **Android Auto**: your liked songs, recently played and playlists on the car's screen, and voice search. NetherFlow
  plays from your phone, so open it there first. Android Auto shows apps from outside Google Play once its *Unknown
  sources* developer setting is on
- **Android TV and Google TV**: NetherFlow for the TV, worked by the remote, from its own file
  (NetherFlow-1.6.11-android-tv.apk). A few phone features, such as Make a story, aren't on it.
  Needs Android 8 or newer; older TVs stay on version 1.6.5. It can't be played to from a phone or computer (version
  1.6.5 can)
- **Updates**: the Windows and Android apps look for a newer release on GitHub and, when you choose to get it, download it
  and check its SHA-256. Windows then asks you to restart to finish (in a folder it can't write to, it opens the release
  page instead), and Android asks before installing. The Linux app doesn't update itself
- Minimised, the app's window draws nothing (on Windows the island still shows, unless you turn it off)

## Themes

One tap changes the whole app: every button, the colours, the fonts, the cursor, the timeline, the background, even how
the lyrics come in. Besides NetherFlow's own look, above, there are six. A seventh, Glass, keeps your own background, mood and
fonts, and turns the panels, bars and buttons over them to frosted glass.

<table>
  <tr>
    <td colspan="3" valign="top"><img src="docs/media/site/theme-glass.webp" alt="The Glass theme: Settings as a pane of frosted glass over violet northern lights"><br><b>Glass</b><br><sub>Panels, bars and buttons of frosted glass over your own background, in the colours behind them: Frost, Clear or Smoke</sub></td>
  </tr>
  <tr>
    <td width="33%" valign="top"><img src="docs/media/site/theme-stickman-960.webp" alt="The Stickman theme"><br><b>Stickman</b><br><sub>Notebook paper and ink, with stick figures dancing to the beat</sub></td>
    <td width="33%" valign="top"><img src="docs/media/site/theme-spider-960.webp" alt="The Spider theme"><br><b>Spider</b><br><sub>A comic book at night, a masked hero swinging through the city, POW and WHAM on the beat</sub></td>
    <td width="33%" valign="top"><img src="docs/media/site/theme-blocks-960.webp" alt="The Blocks theme"><br><b>Blocks</b><br><sub>A blocky world at dusk to fly over, stone buttons and an XP bar</sub></td>
  </tr>
  <tr>
    <td width="33%" valign="top"><img src="docs/media/site/theme-tactical-960.webp" alt="The Tactical theme"><br><b>Tactical</b><br><sub>An agent next to the lyrics, a round timer, ACE and CLUTCH banners</sub></td>
    <td width="33%" valign="top"><img src="docs/media/site/theme-ops-960.webp" alt="The Ops theme"><br><b>Ops</b><br><sub>A desert bomb site, smoke and tracers on the kick</sub></td>
    <td width="33%" valign="top"><img src="docs/media/site/theme-redline-960.webp" alt="The Redline theme"><br><b>Redline</b> <sub>· Windows</sub><br><sub>Real cars on real circuits in 3D, a rev counter round the play button</sub></td>
  </tr>
</table>

## Backgrounds

There are 39 moving ones, in the colours of the album cover or of a mood: smoke, northern lights, liquid colour,
starfields, galaxies, kaleidoscopes, fractals and more. Or use a plain gradient, the song's cover, your own pictures or a
YouTube video. A few of them:

<table>
  <tr>
    <td width="33%"><img src="docs/media/backgrounds/smoke.webp" alt="Smoke"><br><b>Smoke</b></td>
    <td width="33%"><img src="docs/media/backgrounds/aurora.webp" alt="Aurora"><br><b>Aurora</b></td>
    <td width="33%"><img src="docs/media/backgrounds/liquid.webp" alt="Liquid"><br><b>Liquid</b></td>
  </tr>
  <tr>
    <td width="33%"><img src="docs/media/backgrounds/cosmos.webp" alt="Cosmos"><br><b>Cosmos</b></td>
    <td width="33%"><img src="docs/media/backgrounds/galaxy.webp" alt="Galaxy"><br><b>Galaxy</b></td>
    <td width="33%"><img src="docs/media/backgrounds/kaleido.webp" alt="Kaleido"><br><b>Kaleido</b></td>
  </tr>
</table>

The app picks the background quality to suit the device, and you can switch the movement off. The look also includes
**73 moods**, **19 timeline styles** and a **beat ring** with screen edges that move with the music.

<a id="vs"></a>

## Compared with the big three

All four apps scored on the ten things that matter most to listeners. NetherFlow comes first overall, but it doesn't win
every category.

<p align="center">
  <img src="docs/media/score.png" width="100%" alt="The score, out of 100: NetherFlow 94.0, Apple Music 78.5, Spotify 78.0, YouTube Music 66.5">
</p>

| Rank | App | Score | Best at |
|:-:|:--|:-:|:--|
| 1 | **NetherFlow** | **94.0** | price, lyrics, the look, privacy, offline, together, discovery |
| 2 | **Apple Music** | **78.5** | sound quality, offline, catalog |
| 3 | **Spotify** | **78.0** | discovery, devices, catalog |
| 4 | **YouTube Music** | **66.5** | catalog (covers, live versions, remixes) |

NetherFlow is **first, or tied for first, in seven categories**. The others beat it on catalog, sound and devices.

<details>
<summary><b>The full breakdown, category by category</b></summary>

<sub>✓ yes · ~ partly · ✗ no</sub>

### Price and what's free

| | NetherFlow | Spotify | Apple Music | YouTube Music |
|:--|:--|:--|:--|:--|
| Price (US, a month) | ✓ **Free** | $12.99 | $11.99 | $11.99 |
| Free version | ✓ everything, unlocked | ~ ads, limited on phones | ✗ just a free trial | ~ ads, no background play on phones |
| Ads | ✓ none of its own | ~ on the free version | ✓ none | ~ on the free version |
| Account | ✓ not needed | needed | Apple ID | Google account |
| **Score** | **10** | 6 | 4 | 5 |

### Catalog

| | NetherFlow | Spotify | Apple Music | YouTube Music |
|:--|:--|:--|:--|:--|
| Songs | everything on YouTube, found through Apple's catalog; plus live radio from around the world and your own song files | 100M+ | 100M+ | 100M+, plus YouTube's covers, live versions and remixes |
| Officially licensed | ✗ it plays the songs from YouTube | ✓ | ✓ | ✓ |
| Podcasts | ✓ podcasts from Apple's directory, saved for offline too | ✓ | ~ in a separate app | ✓ |
| Live concerts | ✓ live concerts from the Internet Archive's Live Music Archive, most of them taped by fans | ✓ official live albums | ✓ official live albums | ✓ official live albums, and YouTube's live versions |
| Audiobooks | ~ free classics only (LibriVox, public domain in the US) | ✓ the bestsellers | ~ in Apple Books | ✗ |
| Can break when YouTube changes something | ~ yes, until an update fixes it | ✓ no | ✓ no | ✓ no |
| **Score** | 8 | **10** | **10** | **10** |

### Sound quality

| | NetherFlow | Spotify | Apple Music | YouTube Music |
|:--|:--|:--|:--|:--|
| Best quality | ~160 kbps Opus (320 kbps from Audius when the artist uploaded it there) | Lossless, up to 24-bit/44.1 kHz | Hi-Res Lossless up to 24-bit/192 kHz, plus Dolby Atmos | 256 kbps |
| Equalizer & sound tools | ✓ built in: presets that can follow each song's style, a volume booster, sound profiles, Crossfeed, Clarity, Loudness at low volume, Night mode and 360 sound | ~ on phones | ✓ presets | ~ the phone's own (Android) |
| Headphone correction | ✓ 6,000+ headphones (AutoEQ) | ✗ | ~ Apple's own headphones | ✗ |
| **Score** | 8 | 8 | **10** | 6 |

### Lyrics

| | NetherFlow | Spotify | Apple Music | YouTube Music |
|:--|:--|:--|:--|:--|
| Synced lyrics | ✓ word by word | ✓ line by line | ✓ word by word | ~ line by line, on many songs |
| Lyrics animations | ✓ 27, plus 59 Extreme looks; on Windows the line can float over your other apps | ✗ | ~ one style (a very good one) | ✗ |
| Karaoke | ✓ Sing | ✗ | ✓ Apple Music Sing | ✗ |
| Lyrics fonts | ✓ 32 | ✗ | ✗ | ✗ |
| **Score** | **10** | 7 | 9 | 5 |

### Look and feel

| | NetherFlow | Spotify | Apple Music | YouTube Music |
|:--|:--|:--|:--|:--|
| Moving backgrounds | ✓ 39, and they can move with the beat; more in the Gallery | ~ Canvas loops, when the artist made one | ~ animated album covers | ~ music videos |
| Themes that change the whole app | ✓ 6, plus Glass over your own background, and the song page's parts can be moved, resized or hidden | ✗ | ✗ | ✗ |
| Colour moods | ✓ 73 | ✗ | ✗ | ✗ |
| **Score** | **10** | 6 | 7 | 6 |

### Discovery

| | NetherFlow | Spotify | Apple Music | YouTube Music |
|:--|:--|:--|:--|:--|
| Recommendations | ✓ Your mix, Discover, Weekly picks, Today's mix, Radio from any song or artist, a mix for the time of day, Mix with a friend, and Autoplay that learns from what you skip and like | ✓ Discover Weekly, AI DJ, daylist | ✓ stations, personal mixes | ✓ Supermix, strong recommendations |
| Curated playlists, charts, new releases | ✓ YouTube Music's charts, moods & genres, and new releases from the artists you follow, with an alert when they're out | ✓ | ✓ | ✓ |
| Your year in music | ✓ your stats, any time | ✓ Wrapped | ✓ Replay | ✓ Recap |
| **Score** | **10** | **10** | 8 | 9 |

### Privacy and ads

| | NetherFlow | Spotify | Apple Music | YouTube Music |
|:--|:--|:--|:--|:--|
| Tracking | ✓ No account, no ads of its own, no tracking of what you do. Each install is counted once, with nothing about you (untick Count me once to skip it) | ~ your listening shapes ads (free) and suggestions | ~ your listening shapes suggestions | ~ tied to your whole Google account |
| Open source | ✓ GPL v3 | ✗ | ✗ | ✗ |
| **Score** | **10** | 4 | 7 | 3 |

### Devices

| | NetherFlow | Spotify | Apple Music | YouTube Music |
|:--|:--|:--|:--|:--|
| Phone | Android | Android, iPhone | iPhone, Android | Android, iPhone |
| Computer | Windows, Linux | Windows, Mac, Linux, web | Mac, Windows, web | ~ web only |
| Same library on all your devices | ✓ encrypted, with one code and no account | ✓ with an account | ✓ with your Apple ID | ✓ with your Google account |
| TV, speakers, car, watch | ✓ plays on Chromecast and other Google Cast devices, and on DLNA TVs and speakers; Android TV and Google TV with an app of their own (Android 8 or newer); Fire TV and older TVs on version 1.6.5 (install the APK); Android Auto (NetherFlow has to be open on the phone, and Android Auto lists apps from outside the Play Store only with its Unknown sources developer setting on), and lyrics on your car's display (Android) | ✓ almost everything | ✓ Apple's devices, and plenty more | ✓ many |
| **Score** | 9 | **10** | 8 | 8 |

### Offline and together

| | NetherFlow | Spotify | Apple Music | YouTube Music |
|:--|:--|:--|:--|:--|
| Download songs | ✓ free, whole playlists at once (but YouTube's terms don't allow it) | ✓ Premium, 10,000 a device | ✓ up to 100,000 in your library | ✓ Premium |
| Listen together, live | ✓ up to 30 people, on Android phones and Windows or Linux PCs, no account, end-to-end encrypted | ✓ Jam | ✓ SharePlay (Apple devices) | ✗ not built in |
| Share a playlist | ✓ a QR code or a link (the songs show up even without the app) | ✓ a link, or a Spotify Code to scan | ✓ a link | ✓ a link |
| Playlists you edit together | ✓ anyone with the link, live, end-to-end encrypted, no account | ✓ | ✓ | ✓ |
| **Offline score** | **10** | 9 | **10** | 9 |
| **Together score** | **10** | 9 | 7 | 5 |

</details>

### Where NetherFlow falls short

- **It isn't a licensed service.** It plays songs from YouTube, so it depends on YouTube. If YouTube changes something,
  features can break until an update fixes them
- **The sound tops out around 160 kbps.** On good headphones, Apple Music's and Spotify's lossless is clearly better
- **No iPhone and no Mac yet.** Windows, Linux, Android and Android TV
- **Audiobooks are free classics only** (LibriVox's), not the bestsellers Spotify and Apple have. Spotify's
  recommendations still learn from far more listeners
- **Artists earn less from your plays** than on the paid apps, since no YouTube ads play. If you love an artist, support
  them directly: buy the merch, go to the show, or stream them on a paid app too

### Which one fits you

- **NetherFlow**: you want your music to *look and feel* extraordinary, lyrics that land on every word, and all of it free,
  with no account and no ads of its own
- **Spotify**: the best all-rounder, for finding new music and podcasts, on almost every device
- **Apple Music**: the best sound, especially on an iPhone or a Mac
- **YouTube Music**: covers, live versions and remixes nobody else has, or you already pay for YouTube Premium

You can also use NetherFlow **alongside** any of them: paste a playlist link from Spotify, Apple Music or YouTube and
it's in.

<sub>**How it's scored:** each app gets 0–10 in each category. Price and catalog count ×15 (they matter most to most
people); sound, lyrics, look, discovery, privacy and devices ×10; offline and listening together ×5. That adds up to a
total out of 100. NetherFlow was scored again in December 2026, for version 1.6.6. US prices as of October 2026, from [Spotify](https://www.spotify.com/us/premium/),
[Apple](https://www.apple.com/apple-music/) and [YouTube](https://www.youtube.com/musicpremium). Spotify, Apple Music and
YouTube Music are trademarks of their respective owners. NetherFlow is not affiliated with, funded by, authorized by, endorsed by or sponsored by
any of them. The scores are the author's own opinion.</sub>

## How it works

NetherFlow doesn't host any music, videos or lyrics. It finds them on other services and plays them straight from there:

| What | From |
|:--|:--|
| Song search, artwork | Apple's iTunes Search API, YouTube Music |
| Playback | FlowStream, NetherFlow's own player: the audio and music videos from YouTube's servers, as YouTube serves them to its own apps; [Audius](https://audius.co) when the artist's own upload is there (320 kbps) |
| Lyrics | [AMLL TTML DB](https://github.com/amll-dev/amll-ttml-db) (open, word by word), [LRCLIB](https://lrclib.net), NetEase Cloud Music, Kugou, YouTube Music (lyrics by LyricFind) |
| Explore | YouTube Music's charts, new releases, moods and genres; your mixes from its radio for the songs you play most |
| Live radio | [radio-browser.info](https://www.radio-browser.info)'s station list; the sound from each station's own server |
| Podcasts | Apple's podcast directory and charts; the episodes from each show's own feed and host |
| Audiobooks | [LibriVox](https://librivox.org)'s recordings (public domain in the US), from the [Internet Archive](https://archive.org) |
| Live concerts | The Internet Archive's [Live Music Archive](https://archive.org/details/etree): free shows, most of them taped by fans |
| Play on a TV or speaker | Google Cast and DLNA, on your own Wi-Fi: the TV or speaker fetches the song itself |
| Headphone correction | [AutoEQ](https://github.com/jaakkopasanen/AutoEq)'s published results (MIT), fetched when you pick your headphones |
| Playlists you make together | NetherFlow's own relay on Cloudflare (public MQTT relays as a backup), end-to-end encrypted with a key from the playlist link |
| Saving for offline | FlowStream saves the audio from YouTube, as YouTube serves it (its best, usually Opus); podcast episodes and audiobook chapters come as their host serves them |
| Redline's circuits | [OpenStreetMap](https://www.openstreetmap.org/copyright) map data and NASA's SRTM heights, made into `pc/assets/race/` ahead of time |

The app is written in [Rust](https://www.rust-lang.org). On Windows and Linux its screens are drawn with
[egui](https://github.com/emilk/egui) and [wgpu](https://wgpu.rs) (`pc/`). The Android app (`pc/android/`) has screens in
Kotlin with [Jetpack Compose](https://developer.android.com/compose) over the same Rust program. The sound engine
(`sound/`) is NetherFlow's own, and so is FlowStream (`pc/src/flow.rs`); it asks YouTube as YouTube's own apps do (see
[NOTICE](NOTICE)). Redline's races are a port of the parts of [three.js](https://threejs.org) they need.

## Building from source

You need a current stable [Rust](https://rustup.rs).

**Windows** (with the MSVC toolchain and the Windows SDK)

```bash
cd pc
cargo build --release    # target/release/netherflow.exe
cargo test --release     # the unit tests
```

`python tools/make_setup.py <folder holding NetherFlow.exe> --public` makes the installer from a build.

**Linux.** `pc/linux-build.sh` cross-builds from Windows in Git Bash. It needs the `x86_64-unknown-linux-gnu` Rust
target, the Android NDK's clang and a sysroot made from Ubuntu 24.04's files (set `NF_LINUX_SYSROOT`; it isn't in the
repository). It builds offline, so run `cargo fetch` first. Then, on Linux or in WSL:

```bash
cd pc
bash linux-build.sh      # in Git Bash on Windows
bash linux/package.sh    # on Linux or WSL: the .deb and .tar.gz, into target/linux-pkg
```

**Android**: you also need a JDK 17, the Android SDK with its NDK, the Rust target `aarch64-linux-android` and Gradle
9.9.3 in `~/.gradle`. The script builds offline, so the crates and Gradle's dependencies must already be downloaded.

```bash
cd pc/android
ABIS=arm64-v8a KIND=release bash build.sh
bash ready.sh app/build/outputs/apk/release/app-release.apk NetherFlow.apk    # sign it
```

`ready.sh` signs with the key in the folder named by `NETHERFLOW_SIGNING` (kept outside the repository: a
`keystore.properties` with `storeFile`, `storePassword`, `keyAlias` and `keyPassword`), and with the debug key otherwise.

## Contributing

Bug reports, ideas for themes and backgrounds, and fixes are all welcome. [Open an issue](https://github.com/volodya-rua/NetherFlow/issues/new/choose)
to report a problem or suggest something, and see [CONTRIBUTING.md](CONTRIBUTING.md) before sending a pull request.
Security issues go privately, as described in [SECURITY.md](SECURITY.md).

<a id="hucla"></a>

## Built by a human and an AI

NetherFlow is a **HuCla** build: **Hu**man × **Cla**ude.

The idea and the vision are Volodya.rua's: what NetherFlow should be, how it looks and feels, every theme and every
background. Every build was tested on a PC and a phone and sent back until it was right.

Most of the code was written by **[Claude](https://www.anthropic.com/claude)**, Anthropic's AI: the player, the lyrics
engine, every shader behind the backgrounds, the 3D races, the Android app, and most of this README.

## Active testers

Thanks to NetherFlow's active testers. Their testing found a lot of bugs and a lot of strange behaviour, and it made the
app better.

| Tester | Where |
| --- | --- |
| **richxoxo** | Discord |
| **unknown_brain_07** | Discord |
| **ready2.play** | Discord |
| **atharvvv.dev** | Discord |

**Co-dev:** richxoxo · **Designing:** richxoxo, Sid <sub>PVT</sub>

## Privacy

NetherFlow has no accounts and no tracking of what you do, and nothing it sends reaches its developer in a form anyone there can read, apart from one install count: each install adds 1 to a public number, once, with nothing about you, unless you untick Count me once. Your settings, library and saved songs
stay on your device, unless you turn on Sync, which keeps your library the same on your devices through NetherFlow's relay, encrypted with a key from your library code. When you use it, it talks directly to the services above (GitHub too: to look for a newer NetherFlow, for the Gallery and for word-by-word lyrics from the AMLL TTML DB; radio-browser.info and stations' own servers for live radio; podcast hosts and the Internet Archive for podcasts, audiobooks and live concerts), which see your IP address. On Windows and Linux, the optional voice pack, and on Windows lyrics timing, are downloaded from Hugging Face. When you tap the mic on Android, your phone's speech service (usually Google's) turns that sentence into words; on Windows, it goes to Microsoft only if you've turned on Online speech recognition in Windows' settings. Play on a TV or speaker talks only to devices on your own Wi-Fi, and the TV or speaker fetches the song itself. A
playlist you share travels inside its link or, as a short link, is kept on NetherFlow's relay, encrypted, with the key only in the link (the page it opens, on GitHub Pages, never gets the songs or the key); one you
edit together is kept on NetherFlow's own relay (on Cloudflare; for now public relays too, as a backup), encrypted with a key from its link, so anyone with the link can read and change it. The full [Privacy Policy](https://volodya-rua.github.io/NetherFlow/legal.html#privacy) is in the app and on the website.

## Legal

- NetherFlow is an independent project. It is **not affiliated with, funded by, authorized by, endorsed by or sponsored by** YouTube, Google,
  Apple, Spotify, Audius, ListenBrainz, the MetaBrainz Foundation, LRCLIB, NetEase, Kugou, the AMLL lyrics database, LyricFind, the Internet Archive and its Live Music Archive, LibriVox, radio-browser.info or any radio station, AutoEQ, Discord, any podcast or its publisher,
  or any artist, label or publisher. All names, trademarks, music,
  videos, lyrics and artwork belong to their respective owners.
- NetherFlow **hosts no music, videos or lyrics**. Everything it plays comes straight from the services above, or your own files, to your device.
- **Saving for offline downloads from YouTube, which YouTube's Terms of Service don't allow**, and copyright law where
  you live may not allow it either. Whether to use it is your choice and your responsibility: only save what you're
  allowed to keep, for your own personal listening.
- NetherFlow plays a YouTube song's own stream with its own engine, not YouTube's player, so YouTube's ads don't appear; YouTube's terms may not allow that.
- The [Terms of Use](https://volodya-rua.github.io/NetherFlow/legal.html#terms) apply to using the app. If you hold rights in something and have a concern,
  contact the developer (below): every notice is reviewed in good faith.
- Redline's 3D races are built from [© OpenStreetMap contributors](https://www.openstreetmap.org/copyright)' map data:
  the circuits and what's round them (ODbL 1.0, as are the track files made from it), with heights from NASA's SRTM
  (public domain) through OpenTopoData. The cars are models from Sketchfab under CC BY 4.0, except the Hoonicorn,
  which is under CC BY-NC-SA 4.0 (non-commercial use only). Each is credited in `pc/assets/race/cars.json` and the app
  (they come inside it); the cars' makers don't endorse or sponsor NetherFlow.
  The race images here show map data © OpenStreetMap contributors.
- The software is provided **as is**, without warranty of any kind (see the license).

## License

NetherFlow is © 2026 Volodya.rua and released under the [GNU General Public License v3](LICENSE), with a few additional
terms in [NOTICE](NOTICE):

- **Use it, change it, share it.** Anyone can, as long as their version stays open source under the same license
- **Keep the credit.** Every copy and every changed version shows "NetherFlow by Volodya.rua", with a link here, in
  its credits
- **A name and logo of its own.** A changed version needs its own name and icon. The NetherFlow name and logo aren't
  licensed to anyone

NetherFlow 1.3.1 and earlier came out under the MIT License, and copies of those keep it.

Third-party material keeps its own license: the typefaces in `pc/assets/fonts/` (SIL Open Font License 1.1; Permanent Marker, Special Elite and Yellowtail under the Apache License 2.0), Microsoft's Fluent Emoji in `pc/assets/emoji/` (MIT), one Material Icons icon (Apache 2.0), the race's cars (CC BY 4.0; the Hoonicorn CC BY-NC-SA 4.0, for non-commercial use only, so leave it out of anything you sell), the changed copies of epaint, egui-wgpu and wgpu-hal in `pc/vendor/` (MIT or Apache 2.0), parts carried over from three.js (MIT) and jsQR (Apache 2.0), Star Nest and Hash without Sine (MIT), and Chromium's HRTF data (BSD 3-Clause). The builds also include the Rust libraries listed in the app (and AndroidX and Kotlin on Android), each under its own license. The three songs on the website in `docs/media/music/` are by HoliznaCC0, in the public domain (CC0 1.0). All license texts are in [`pc/assets/about/licenses/`](pc/assets/about/licenses); the full list of components is in the app under About › Licenses.

<a id="hit-me-up"></a>

## Contact

Questions, bug reports and theme ideas are welcome. [Open an issue](https://github.com/volodya-rua/NetherFlow/issues), or
reach Volodya.rua on [Instagram](https://www.instagram.com/volodya.rua/) or by [email](mailto:volodya.rua@gmail.com).

<p align="center"><sub>NetherFlow by <b>Volodya.rua</b> · a HuCla build</sub></p>
