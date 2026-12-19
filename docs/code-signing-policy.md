# Code signing policy

**The Windows files are not signed yet.** Multabs is getting ready to ask the SignPath Foundation, which signs open source projects for free. This page says how it will work once the project is accepted:

> Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org)

## What will be signed

- `multabs.exe`, the app
- `Multabs-windows-x64.exe`, its installer

Windows will show *SignPath Foundation* as the publisher, because the certificate is theirs.

## How a release is made

1. The files are built from the `main` branch of this repository by [GitHub Actions](../.github/workflows/build.yml), never on someone's computer.
2. SignPath checks that they come from that build.
3. An approver accepts each signature by hand.
4. The signed app is installed on Windows and tested before it is published.

## Who does what

| Role | Who |
| --- | --- |
| Committers and reviewers | [risewulf](https://github.com/risewulf) |
| Approvers | [risewulf](https://github.com/risewulf) |

Changes suggested by anyone else are reviewed before they are accepted.

## Updates

Automatic updates have a signature of their own, since version 0.3.0. Multabs refuses an update that was not signed with the key of the project.

## Privacy

Multabs has no server and collects nothing about you. The [privacy policy](privacy.md) lists every request it makes by itself.

## Something wrong?

If a file that claims to be Multabs looks suspicious, [open an issue](https://github.com/risewulf/Multabs/issues). Once the files are signed, you can also write to support@signpath.io.
