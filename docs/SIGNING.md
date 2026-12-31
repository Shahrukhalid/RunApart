# Signing, step by step

For the owner. The build does everything below by itself as soon as the values are in GitHub. Until then it releases unsigned downloads, which update themselves too. The first signed version reaches everyone as an ordinary update. Only a new version is signed, not every change.

Put values only into **Settings, Secrets and variables, Actions** of the repository. Never into a file, an issue or a chat.

## macOS

You need the [Apple Developer Program](https://developer.apple.com/programs/enroll/), 99 USD a year. As a person, use your legal name; it is shown as the maker of the app. A company needs a D-U-N-S number.

### 1. The certificate

1. On your Mac open **Keychain Access**. Menu **Certificate Assistant, Request a Certificate From a Certificate Authority**. Enter your email address, choose **Saved to disk**.
2. On [developer.apple.com](https://developer.apple.com/account/resources/certificates/list) choose **+**, then **Developer ID Application**, and upload that file. Download the certificate and open it, so it lands in your keychain.
3. In Keychain Access, under **My Certificates**, right-click **Developer ID Application: …** and choose **Export**. Format `.p12`, with a long password.
4. In Terminal: `base64 -i Certificates.p12 | pbcopy`. The text is now on the clipboard.

### 2. The key for Apple's check

1. On [App Store Connect](https://appstoreconnect.apple.com/access/integrations/api) open **Users and Access, Integrations, App Store Connect API, Team Keys**. Make a key with the role **Developer**.
2. Download the `.p8` file. Apple offers it once. Note the **Key ID**, and the **Issuer ID** above the list.
3. In Terminal: `base64 -i AuthKey_….p8 | pbcopy`.

### 3. Five secrets in GitHub

| Secret | Value |
|---|---|
| `MACOS_CERTIFICATE` | The text from step 1.4 |
| `MACOS_CERTIFICATE_PASSWORD` | The password of the `.p12` file |
| `NOTARY_KEY` | The text from step 2.3 |
| `NOTARY_KEY_ID` | The Key ID |
| `NOTARY_ISSUER` | The Issuer ID |

Keep the `.p12` and `.p8` files in a safe place and delete them from Downloads. The next version is then signed. If Apple says no, the build stops, prints the reason and releases nothing.

## Windows

[SignPath Foundation](https://signpath.org) signs open source projects for free. It decides itself whom it accepts.

1. [Apply](https://signpath.org/apply) with this repository. The [code signing policy](CODE-SIGNING-POLICY.md) they ask for is ready.
2. When accepted, make a project with the slug `runapart` and two artifact configurations, both for a zip with programs in it: `program` for `RunApart.exe` and `Uninstall.exe`, and `installer` for `RunApart-*-setup.exe`. Set the product name to `RunApart` in both.
3. In GitHub, **Settings, Actions, General**, add `signpath/github-action-submit-signing-request@*` to the allowed actions.
4. Set in GitHub:

| | Name | Value |
|---|---|---|
| Secret | `SIGNPATH_API_TOKEN` | Token of the CI user in SignPath |
| Variable | `SIGNPATH_ORGANIZATION_ID` | From the address in SignPath |
| Variable | `SIGNPATH_SIGNING_POLICY` | `release-signing` |

With every new version, SignPath asks twice for your approval, for the program and for the installer. The build waits 50 minutes each time. The uninstaller is signed together with the program.

`test-signing` would publish files with a certificate that Windows does not trust. Try it on a branch, not with a release.

## Afterwards

Take the lines about the blocked first start out of the README and out of [Known limits](KNOWN-LIMITATIONS.md), and update the state in the [code signing policy](CODE-SIGNING-POLICY.md).
