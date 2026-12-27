# Security policy

Thanks for helping keep NetherFlow and the people who use it safe. If you've found a security problem, please report it
privately as described here, not in a public issue, discussion or post.

## Supported versions

Only the latest release gets security fixes. It is on
[GitHub](https://github.com/volodya-rua/NetherFlow/releases/latest). If you're on an older version, please
update first and check that the problem is still there. Older TVs stay on 1.6.5; report problems there too.

## How to report

Use either:

- **GitHub's private reporting:** [report a vulnerability](https://github.com/volodya-rua/NetherFlow/security/advisories/new)
  (only you and the developer can see it), or
- **Email:** [volodya.rua@gmail.com](mailto:volodya.rua@gmail.com), with "NetherFlow security" in the subject.

Please include:

- what the problem is and what someone could do with it
- the NetherFlow version and platform (Windows, Linux, Android or Android TV)
- the steps to reproduce it, or a proof of concept
- whether you'd like to be credited, and under what name

## What happens next

- You'll get a reply within **7 days** saying the report arrived.
- The developer checks it and keeps you posted on what's being done.
- A confirmed problem is fixed in a new release, with the release notes saying what was fixed. The aim is to fix it
  within **90 days**, sooner when users are at risk.
- Please keep the details private until the fix is out, or until 90 days have passed, whichever comes first. If more
  time is needed, the developer will ask you and explain why.
- You're credited in the release notes if you'd like to be.

NetherFlow is free and made by one person, so there's no bug bounty.

## What's in scope

NetherFlow's own code in this repository, including:

- the app for Windows, Linux, Android and Android TV (and 1.6.5 on a TV that still runs it)
- the in-app updates and how they're checked
- NetherFlow's relay: Listen together, Sync, shared playlists, listen-together requests and the install count
- the encryption of Listen together, Sync, phone and PC sync, and playlists you edit together
- the app's local servers, and anything that reaches the device from outside, `netherflow://` links included
- the files and codes it opens: the Gallery's downloads, theme and settings codes, pictures, song files and playlist files
- the Android Auto media service and what it lets other apps read
- Play on a TV or speaker: how the app finds devices on your Wi-Fi, its connection to the chosen device, and what it accepts back from it
- NetherFlow on a TV (1.6.5) as a receiver: the listener it opens on your Wi-Fi, what it accepts, and what it fetches
- the QR scanner and the Spotify data import: what they accept from a code, a picture or a file
- the website (volodya-rua.github.io/NetherFlow) and its shared-playlist page

Out of scope:

- **Problems in the services NetherFlow uses** (YouTube, Apple, Spotify, Audius, the lyrics and radio services, the public
  MQTT relays, GitHub and others). Report those to the service.
- **Problems in the components NetherFlow includes** (the Rust libraries, AndroidX, on Android TV 1.6.5 Capacitor, and
  the others listed under About › Licenses). Report those upstream. But do tell us if a NetherFlow release ships a
  version with a known vulnerability.
- Denial of service, spam, social engineering, and attacks that need someone's unlocked device in your hands.

## Good-faith research

The developer won't take legal action against research done in good faith under this policy. That means you:

- only test against your own devices, accounts and data
- don't access, change or keep anyone else's data, and stop and report if you come across it
- don't flood or disrupt the public relays, GitHub or any other service
- give a reasonable time to fix the problem before telling anyone else

Thank you.
