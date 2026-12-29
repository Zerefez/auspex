# Code signing policy

**Releases are not signed yet.** Auspex plans to apply for free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org). This page says how signing will work, and will be updated once it does.

## What gets signed

Only `auspex.exe`, `auspex-arm64.exe`, `auspex-x86.exe` and `sensor_test.exe`, built by GitHub from the code in this repository. Nothing that was built on a private PC is signed.

## Who does what

- Author and reviewer: [Zerefez](https://github.com/Zerefez). Changes from others are reviewed before they are merged.
- Approver: [Zerefez](https://github.com/Zerefez). Every release is approved by hand before it is signed.

## Privacy

Auspex collects nothing and sends no personal data. It goes online only for this:

| When | Where | What for |
|---|---|---|
| You open Settings, at most once an hour, or click **Check** | github.com | To see the number of the newest version |
| You click **Update** | github.com | To download that version |
| You say yes to PawnIO | github.com | To download its installer |

As with every website, GitHub sees your IP address then. See [GitHub's privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).

## Check where a file comes from

Every release after v0.3.0 has a proof that GitHub built it from this code. With the [GitHub CLI](https://cli.github.com):

```
gh attestation verify auspex.exe --repo Zerefez/auspex
```

## Report a problem

If a file looks wrong, open an [issue](https://github.com/Zerefez/auspex/issues).
