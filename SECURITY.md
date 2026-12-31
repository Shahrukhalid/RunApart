# Security

Please report a security problem privately: on this repository, open **Security** and choose **Report a vulnerability**, or write to info@nexonictechnologies.com. Please do not open a public issue for it.

## What RunApart protects, and what it does not

RunApart gives each copy its own data folder. That helps to keep accounts from getting mixed up, but it does not see which account is signed in, and it is not a security barrier. Every copy's folder belongs to your user on the computer, so any program you run can read it. For strict separation between clients, use separate user accounts or computers.

RunApart does not:

- read, copy or change passwords, cookies or tokens
- change, copy or re-sign installed apps
- ask for administrator rights or install services
- close programs, except its own copies: when you choose Close, or a new copy that ignored its folder right after the start. When you remove or empty a closed copy, helpers of it that still run from its folder are ended first
- end a copy by force, unless you confirm that in a separate question
- send anything about you over the network. It asks GitHub for new versions, and makers of apps for their icon. Such a picture is read with strict limits on its size, and only from the places that are built in

## Checks before something opens

- The app must be signed by the expected maker, or be the expected Windows app package. A look-alike is refused. Apps whose maker cannot be verified are not opened. The one exception is Antigravity IDE on Windows, which its maker does not sign: it is known only by the place where its installer puts it.
- Only the apps built into RunApart can be started.
- Every value is passed as one separate argument. No shell is involved, also not in the small shortcut apps on macOS, which only contain the number of a copy.
- The folders of copies get random names and are checked to be real folders inside RunApart's own area. Links are refused.
- API keys and folder settings of other copies are removed from the environment of what is started.
- If it is unclear whether a copy is open, or which program uses its folder, nothing is started, shown, closed or removed.
- Folder, program and process are looked at again right before anything is closed.
- Tokens are never read.

## Links from the browser

At the end of a sign-in the browser calls the app with a link such as `claude://...`. The system knows one receiver for each kind of link. While an app has copies, RunApart is that receiver, asks which copy the link is for and passes it on.

- Only links of the supported apps are accepted, without spaces, quotes or control characters, and up to 16,000 letters.
- A link can hold a key to an account. It is never saved, logged or shown, and goes only to the copy or the normal app that you choose.
- On Windows it is an argument to the maker's own app, behind `--`, so nothing in it counts as an option. On a Mac it is the same system message that macOS itself would send.
- When the last copy of an app is gone, when you switch it off, or when RunApart is removed on Windows, the links go to the app itself again. On a Mac, delete your copies or switch it off before you delete RunApart; otherwise macOS picks the app again by itself.
