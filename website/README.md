# fsr landing page

The landing page is a static Vite site. Its install instructions intentionally
point at the versioned GitHub Release binaries rather than the retired npm CLI.

## Local preview

```bash
cd website
yarn install --frozen-lockfile
yarn dev
```

## Production build

```bash
cd website
yarn build
```

Vite writes the deployable static files to `website/dist/`.

## Deploy to fscr.one

The site is on Firebase Hosting: project `fscr-4a87c`, site `fscr`.

### One-time setup

1. Install the CLI: `npm install -g firebase-tools`
2. In a real terminal (these commands fail without one), log in with the Google
   account that owns the project and select it for this folder:

   ```bash
   cd website
   firebase login:add
   firebase login:use <that-email>
   ```

   If it is your only Firebase account, `firebase login` is enough.

### Every deploy

From the repository root:

```bash
fsr run website:deploy
```

Then check that the date is today:

```bash
curl -sI https://fscr.one | grep -i last-modified
```

A `403 The caller does not have permission` error means the wrong account is
selected. Run `firebase login:list` inside `website/`.

## Content checklist

Before deploying, verify that the page advertises the current release, the
macOS/Linux and Windows installers, and `fsr self-update`. The release assets
and checksums are the source of truth:

https://github.com/agrublev/freedcamp-script-runner/releases/latest
