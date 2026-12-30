# Security

Please report a security problem privately: on this repository, open **Security** and choose **Report a vulnerability**, or write to info@nexonictechnologies.com. Please do not open a public issue for it.

## What RunApart protects, and what it does not

RunApart keeps accounts from getting mixed up. It is not a security barrier. Every copy's folder belongs to your user on the computer, so any program you run can read it. For strict separation between clients, use separate user accounts or computers.

RunApart does not:

- read, copy or change passwords, cookies or tokens
- change, copy or re-sign installed apps
- ask for administrator rights, install services, or change which app opens links
- close or end programs, except its own copies: when you choose Close, or when a copy ignores its folder
- send anything over the network

## Checks before something opens

- The app must be signed by the expected maker, or be the expected Windows app package. A look-alike is refused. The one exception is Antigravity IDE on Windows, which its maker does not sign.
- Only the apps built into RunApart can be started.
- Every value is passed as one separate argument. No shell is involved, except in the small shortcut apps on macOS, which contain one fixed command and the number of a copy.
- The folders of copies get random names and are checked to be real folders inside RunApart's own area. Links are refused.
- API keys and folder settings of other copies are removed from the environment of what is started.
- If it is unclear whether a copy is open, nothing is started or removed.
