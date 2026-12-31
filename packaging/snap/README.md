# Snap Store

The release workflow uploads both architectures to stable, then updates the
listing from the amd64 package with `snapcraft upload-metadata`. It also sends
the four screenshots in the order defined in `packaging/metadata/ovenbird.json`.
The script checks their SHA-256 hashes and uses the
[Snap Store binary metadata API](https://dashboard.snapcraft.io/docs/reference/v1/snap.html#managing-snap-metadata).
It retains the store icon and banner, replaces the screenshot list, and checks
the result. It never requests a forced update. Store conflicts or unexpected
media stop the job so the listing can be reviewed.

Set `SNAPCRAFT_STORE_CREDENTIALS` to the output of `snapcraft export-login`.
Restrict it to the `ovenbird` snap and the stable channel. Publishing and
listing updates need `package_push`, `package_release`, `package_update` and
`package_access`. Keep the credentials in the repository secret.

If the store rejects a conflict, review the listing in the publisher dashboard
before retrying the failed metadata job. A successful binary upload is a
separate step and does not need to be repeated for a listing retry. Categories
are managed in the dashboard.
