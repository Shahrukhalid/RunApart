# Security

Please report a security problem privately: on this repository, open **Security** and choose **Report a vulnerability**, or write to info@nexonictechnologies.com. Please do not open a public issue for it.

## What RunApart protects, and what it does not

RunApart gives each copy its own data folder. That helps to keep accounts from getting mixed up, but it does not see which account is signed in, and it is not a security barrier. Every copy's folder belongs to your user on the computer, so any program you run can read it. For strict separation between clients, use separate user accounts or computers.

RunApart does not:

- read, copy or change passwords, cookies or tokens
- change, copy or re-sign installed apps
- ask for administrator rights, install services, or change which app opens links
- close programs, except its own copies: when you choose Close, or a new copy that ignored its folder right after the start
- end a copy by force, unless you confirm that in a separate question
- send anything over the network

## Checks before something opens

- The app must be signed by the expected maker, or be the expected Windows app package. A look-alike is refused. Apps whose maker cannot be verified are not opened.
- Only the apps built into RunApart can be started.
- Every value is passed as one separate argument. No shell is involved, except in the small shortcut apps on macOS, which contain one fixed command and the number of a copy.
- The folders of copies get random names and are checked to be real folders inside RunApart's own area. Links are refused.
- API keys and folder settings of other copies are removed from the environment of what is started.
- If it is unclear whether a copy is open, or which program uses its folder, nothing is started, shown, closed or removed.
- Folder, program and process are looked at again right before anything is closed.
- Links that finish a sign-in are never intercepted, and tokens are never read.
