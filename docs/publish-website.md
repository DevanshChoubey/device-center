# The website

The folder `site/` is a finished page: no build, nothing loaded from other servers. It is **not published** until you do the steps below.
Nothing here happens by itself: a change on `main` does not change the published page before you start the workflow again.

## Put it online the first time

You need to be an owner or administrator of the repository on GitHub.

1. Merge the branch with the website into `main`.
2. On GitHub open **Settings**, then **Pages**. Under **Build and deployment**, **Source**, choose **GitHub Actions**. There is nothing to save.
3. Open **Actions**, choose **website** in the list on the left, then **Run workflow**, branch `main`, **Run workflow**.
4. Wait for the two green marks. The address stands in the job **publish**. It should be <https://devanshchoubey.github.io/device-center/>.
5. Open it on a computer and on a phone. Then put the address into the repository's **About** box (the gear on the front page), if you want.

If step 3 says that the environment `github-pages` does not allow the branch: **Settings**, **Environments**, **github-pages**, and allow `main`.

## Put a change online

Merge it into `main`, then do step 3 again. The workflow first checks the page. If it says that the list of models is not up to date, see below.

## The list behind "Does it work with mine?"

It is made from our own lists (`docs/devices.md`, `docs/confirmed.json`, the audit files, the lists in `crates/dc-protocol`).
The `lint` job checks `site/models.js` on every pull request and push to `main`. Publishing remains manual.
After changing what a model can do, run these commands and commit any updates to `site/models.js` with the change.

```bash
python3 -B -I scripts/site-models.py            # make it again
python3 -B -I scripts/site-models.py --check    # only look
python3 -B -I scripts/site-models.py --counts   # numbers per brand, to compare with README.md
python3 -B -I scripts/test_site.py              # the tests of the page and of the list
```

When it cannot read something it stops and says where. It does not guess, and the old list stays.

The words on the page itself, such as "What it cannot do", are written by hand in `site/index.html`. When a release adds one of these things, change
them there and in `README.md`.

## Pictures and film

- **Pictures:** made from `docs/images` with `python3 -B -I scripts/site-pictures.py` (needs Pillow). Run it when those change.
- **Film:** put a clip of about 30 seconds into `site/video.mp4` (H.264, best below 10 MB) and run `python3 -B -I scripts/site-page.py`. This switches the
  player on. Until then the page shows nothing of it. If the film has speech, it also needs captions (a `<track>` in `site/index.html`).

## Another name

The name and the addresses are in `site/site.json`. One command changes them everywhere on the page:

```bash
python3 -B -I scripts/site-page.py --name "New Name" --package new-name \
    --repository https://github.com/DevanshChoubey/new-name \
    --address https://devanshchoubey.github.io/new-name/
```

`--package` is the name in the files of a release (`device-center_…_amd64.deb`), so change it only when those change. The icon comes from
`packaging/icon`.

## Your own domain, later

1. Buy the domain. On GitHub, under your **account's** Settings, **Pages**, **Add a domain**, prove that it is yours. Do this first, so that
   nobody else can use it for a page of theirs.
2. At the company where you bought it, set the DNS entries. For `www.example.org`: a `CNAME` to `devanshchoubey.github.io`. For
   `example.org` without `www`: the `A` and `AAAA` addresses from
   [GitHub's page about it](https://docs.github.com/en/pages/configuring-a-custom-domain-for-your-github-pages-site/managing-a-custom-domain-for-your-github-pages-site).
   Do not set an entry for `*.example.org`.
3. In the **repository's** Settings, **Pages**, **Custom domain**: write the domain, **Save**. When it is offered, switch on **Enforce HTTPS**. This can take
   some hours.
4. Run `python3 -B -I scripts/site-page.py --address https://www.example.org/`, merge it, and start the workflow again. The old address then leads
   to the new one.

## Take it offline

**Settings**, **Pages**, the three dots beside the address, **Unpublish site**. Without **Pages** the workflow only fails; nothing else depends on it.
