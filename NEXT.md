# Next

1. **Real accounts.** On a separate test computer, keep the normal copy plus A and B open with test accounts, following the acceptance test: names shown in the app, signing out of A leaves B alone, reopening in reverse, restarting the computer, an update, removal. Start with Claude (three accounts), then ChatGPT in the browser, VS Code and Grok Build. Only then change "Unknown" to "Separate" in `adapter.rs`.
2. **Signing.** An Apple Developer ID with notarization (`SIGN_IDENTITY` in `packaging/macos/package.sh`) and a Windows certificate.
3. **Licence.** The owner has to choose one.
4. ChatGPT Desktop: confirm or disprove the reported side effect on the browser extension in the desktop app lab. The recipe is written but switched off.
5. DeepSeek Harness, Kimi Work and Kimi Code Desktop: find out how each stores its data before writing a recipe.
6. Intel Macs and Windows on ARM: build and test separately.
7. Try it with five people who have not seen it: can they create three profiles and reopen the right one without help?
8. Screen readers: listen through one full journey with VoiceOver and with Narrator. The names are tested automatically, the experience is not.
9. A name that mixes left-to-right and right-to-left words is still drawn in simple left-to-right order.
