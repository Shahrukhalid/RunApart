# Next

1. **Real accounts.** Two test accounts per app, never your main ones. Sign in to both beside the normal app, use them for a day, sign out of one, restart the computer, update the app, remove one. [The list to tick](docs/TRIAL.md). Write down app version, system and way of signing in in [Compatibility](docs/COMPATIBILITY.md).
2. **Windows 10 and 11**, on a real desktop: window to the front, notification area, high-resolution screen.
3. **Signing.** Everything is prepared and switched off. Releases do not wait for it. It needs an Apple Developer membership and a certificate for Windows from SignPath. [Step by step](docs/SIGNING.md).
4. **The secret half of the key for updates** has to be in the environment `release` as `RUNAPART_UPDATE_KEY`. The public half is in RunApart since 31 December 2026. [Step by step](docs/UPDATES.md#keys).
5. **Antigravity**, when Google offers a supported way to keep two logins on one computer.
6. Screen readers: listen through making and opening a copy with VoiceOver and with Narrator.
7. Intel Macs and Windows on ARM: build and test separately.
8. More apps, when someone asks for them. Each needs a trial on a throwaway computer first.
