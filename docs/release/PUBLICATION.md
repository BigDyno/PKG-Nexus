# GitHub publication plan · v1.0.0

**No remote mutation is authorized.** This is a PowerShell runbook for a future authorized operator. Review each phase separately and stop on any error. Local v1.0.0 approval covers only local preparation. Do not paste the whole document into a shell.

## 1. Read-only preflight

GitHub CLI 2.106.1 reported BigDyno active through the Windows keyring over HTTPS. The authenticated API returned 404 for the intended repository. That can mean absent or inaccessible. No origin was configured. Recheck before any change. If the repository exists, inspect its visibility, default branch, owner, security settings and history. Do not create a duplicate or replace existing refs. Local help was checked for repo create/edit and release create/edit. The remote operations below have never been run for this project.

```powershell
$repo = 'BigDyno/PKG-Nexus'
$tag = 'v1.0.0'
$title = 'PKG Nexus v1.0.0 — Initial Stable Release'
$description = 'A modern, lightweight PS4 package sender for Windows, built with Rust and Tauri. Featuring transfer queues, embedded package artwork, live throughput monitoring and an offline-first design.'
$topics = 'ps4,playstation-4,homebrew,pkg-sender,remote-package-installer,rust,tauri,react,windows,open-source'
$zip = 'PKG-Nexus-v1.0.0-windows-x64.zip'
gh api user --jq .login
gh config get git_protocol --host github.com
gh repo view $repo --json nameWithOwner,visibility,defaultBranchRef
git remote
git status --short --branch
git show -s --format='%H %s' $tag
if ((git rev-parse HEAD) -ne (git rev-parse "refs/tags/$tag^{commit}")) { throw 'Check tag' }
foreach ($line in Get-Content artifacts/SHA256SUMS.txt) {
    $hash,$file = $line -split '  ',2
    if ((Get-FileHash -LiteralPath "artifacts/$file").Hash -ne $hash) { throw $file }
}
```

## 2. Private creation and configuration · approval required

Only after the owner confirms absence, create a private, empty repository. If the repository already exists, skip creation. Verify the intended private destination before connecting it or pushing. Skip adding origin if it is already correct. Stop on any existing conflicting tag, branch, remote or unexpected file. GitHub Actions can start on push. Review the workflow and action permissions before authorizing the push.

```powershell
gh repo create $repo --private --description $description
gh repo view $repo --json nameWithOwner,visibility
git remote add origin https://github.com/BigDyno/PKG-Nexus.git
git ls-remote origin
gh repo edit $repo --description $description --add-topic $topics
gh api --method PUT "repos/$repo/vulnerability-alerts"
gh api --include "repos/$repo/vulnerability-alerts"
```

Confirm the dependency graph is enabled where available. Review repository Actions settings, restrict default workflow token permissions to read-only and leave secrets unset. Do not enable paid security products without separate approval. Review [GitHub's repository API](https://docs.github.com/en/rest/repos/repos) for eligibility.

## 3. Push and draft · approval required

Use only the named branch and tag. Review hosted checks after the branch push before pushing the tag. If the hosted workflow fails, stop and investigate. Do not force-update tags.

```powershell
git push --set-upstream origin main
gh run list --repo $repo --branch main
git push origin refs/tags/v1.0.0:refs/tags/v1.0.0
git ls-remote origin refs/heads/main refs/tags/v1.0.0
gh release create $tag "artifacts/$zip" artifacts/SHA256SUMS.txt artifacts/SBOM.cdx.json --repo $repo --verify-tag --draft --title $title --notes-file docs/release/RELEASE-NOTES-v1.0.0.md
gh release view $tag --repo $repo --json isDraft,tagName,assets
```

Inspect the draft. Download its three assets into a fresh directory and compare against the local approved copies. Keep the independent review ZIP private. GitHub generates source archives from the tag. The manifest excludes itself and GitHub-generated archives.

## 4. Visibility change · separate approval required

Review repository history, issues, access permissions, Actions logs and artifacts before changing visibility. Confirm the release is still a draft. Visibility changes can expose historical data.

```powershell
gh repo edit $repo --visibility public --accept-visibility-change-consequences
gh repo view $repo --json visibility
```

## 5. Public security settings · separate approval required

Confirm eligibility and permissions before enabling [private vulnerability reporting](https://docs.github.com/en/rest/repos/repos#enable-private-vulnerability-reporting-for-a-repository). Confirm the API reports enabled and verify the reporter experience before advertising the channel. Review secret scanning and push protection availability first.

```powershell
gh api --method PUT "repos/$repo/private-vulnerability-reporting"
gh api "repos/$repo/private-vulnerability-reporting"
gh repo edit $repo --enable-secret-scanning
gh repo edit $repo --enable-secret-scanning-push-protection
```

## 6. Publish · separate final approval required

```powershell
gh release edit $tag --repo $repo --draft=false --latest
gh release view $tag --repo $repo --json url,isDraft,tagName,assets
```

Check all public links and hashes as a signed-out visitor. Use [website handoff](WEBSITE-RELEASE-INFO.md) only after verification. No website deployment is part of this procedure.
