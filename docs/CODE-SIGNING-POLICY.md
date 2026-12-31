# Code signing policy

**State:** downloads are not signed by a known developer yet. This page says how it will be once they are. Updates are checked all the same, with the project's own key: [Updates](UPDATES.md).

- **Windows:** planned are free code signing provided by [SignPath.io](https://about.signpath.io) and a certificate by [SignPath Foundation](https://signpath.org). The project has not applied yet.
- **macOS:** signed with the owner's Apple Developer ID and checked by Apple.

## What gets signed

Only what GitHub built from this repository, from a commit on `main`, after all checks passed: `RunApart.exe`, the Windows installer, `RunApart.app` and its disk image. Nothing is signed on a private computer, and nothing by somebody else.

## Who

| Role | Who |
|---|---|
| Author, may change the source | [Shahrukh Khalid](https://github.com/Shahrukhalid) |
| Reviewer, looks at changes by others | [Shahrukh Khalid](https://github.com/Shahrukhalid) |
| Approver, allows each signature | [Shahrukh Khalid](https://github.com/Shahrukhalid) |

Two-factor sign-in is required for GitHub and SignPath.

## Privacy

RunApart sends nothing about you to other computers. It asks GitHub for a newer version of itself, once a day, unless you switch that off. The apps it opens are made by others and have their own policies. More in [Privacy](PRIVACY.md).

## Something wrong with a signed file?

Write to info@nexonictechnologies.com or use the private report under **Security** on GitHub.
