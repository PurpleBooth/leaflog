# Leaflog documentation

## What it does

Leaflog installs as the **Leaflog** sidebar tab (admins only). Its
pages are served through Home Assistant ingress under
`/api/hassio_ingress/<token>/` with all-relative URLs, so deep links
and refreshes keep working.

The grow diary covers grows and plants. Each grow carries its strain
label, photoperiod and Advanced Settings. Around them sit an action
and photo log with automatic HA sensor capture through per-grow
bindings, a phase forecast, and feeding schedules fitted to the
plant's real timeline. Environment coaching covers VPD, lamp height
and substrate-aware pH/EC/TDS guidance.

## Data and backups

Everything Leaflog stores lives in the add-on `/data` directory.
Backups keep your database and photos. Photo thumbnails are excluded
from backups; they are regenerated on demand.

## Privacy

- The app never calls the cloud. Imports are user-triggered only.
- Uploaded photos are stripped of EXIF/GPS metadata.
- The Supervisor token never reaches the browser and is never logged.
- Supervisor calls are read-only, with one opt-in exception: when you
  turn on env-alert notifications in Settings, alerts are raised as
  Home Assistant persistent notifications. They are rate-limited
  (at most one per alert type per hour) and always respect quiet
  hours.

## Verifying the image

Every published image is signed with
[cosign](https://docs.sigstore.dev/cosign/signing/overview/)
(keyless, Sigstore), scanned with Trivy and carries an SBOM. The
Supervisor does not check signatures, so this step is optional. To
verify an image yourself:

```sh
cosign verify \
  --certificate-identity 'https://github.com/PurpleBooth/leaflog/.github/workflows/image.yml@refs/tags/v0.26.0' \
  --certificate-oidc-issuer 'https://token.actions.githubusercontent.com' \
  ghcr.io/purplebooth/leaflog@sha256:<digest>
```

Use the digest from
`docker buildx imagetools inspect ghcr.io/purplebooth/leaflog:<version>`.

## Troubleshooting

Open the app from the Home Assistant sidebar or through ingress. It
refuses direct connections from other addresses; only the Supervisor
ingress proxy may talk to it. The add-on log shows the listening port
and the mode banner.
