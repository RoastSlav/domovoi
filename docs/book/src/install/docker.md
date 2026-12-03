# Docker

The hub image is `ghcr.io/roastslav/domovoi`, for `linux/amd64` and `linux/arm64`. It is a static binary on a distroless base, running as an unprivileged user. It needs no config file.

## Run it

```sh
docker volume create domovoi
docker run -d --name domovoi --restart unless-stopped \
  -p 7420:7420 -p 7421:7421 \
  -e DOMOVOI_AGENT_SERVER__PUBLIC_URL=wss://<docker-host>:7421 \
  -v domovoi:/var/lib/domovoi \
  --ulimit nofile=65536:65536 \
  ghcr.io/roastslav/domovoi:latest
docker cp domovoi:/var/lib/domovoi/setup-link.txt setup-link.txt
```

Replace `<docker-host>` with the name or address other machines use to reach the machine running Docker, for example `wss://192.168.1.20:7421`. Without it the enroll command dials the container's own name (`wss://domovoi:7421`), which no other machine can resolve. If you leave it out, the Add host dialog fills in the address you opened the UI with, on the agent port, and lets you edit it before you copy the command; the Settings page can set it permanently.

`--ulimit nofile=65536:65536` raises the open-file limit. Every connection to the hub is one file descriptor, and a low limit (some hosts start containers with 1024 or less) lets idle connections use them all, so the UI and the agents stop answering with "too many open files" in the log. The hub also limits how many connections it accepts at once and drops idle ones, and it logs a warning at start (`the open-file limit is low`) when it runs with fewer than 4096.

The hub does not print the setup link to its output, because in a container the output is the log and the link is a credential until the first account exists. It writes the link to `setup-link.txt` in its data directory, readable only by the hub's account, and logs only that path. The image has no shell, so copy the file out with `docker cp` as above and open it (on Linux or macOS, `docker cp domovoi:/var/lib/domovoi/setup-link.txt - | tar -xO` prints it). A hub started with `docker run -t` is still logged, so it too writes the file. The file is removed at the next start after the account exists.

Open the setup link and create the admin account, then continue with the [quick start](../quick-start.md). The link points at `http://127.0.0.1:7420`.

The hub only accepts requests from the address it was told is its own, so the address in the browser must be exactly `http://127.0.0.1:7420` unless you set `DOMOVOI_WEB__PUBLIC_URL`. That matters whenever you publish the web port on something other than 7420, or open the link from another machine. Add the browser's address to the run command, for example for host port 8080:

```sh
docker run -d --name domovoi --restart unless-stopped \
  -p 8080:7420 -p 7421:7421 \
  -e DOMOVOI_WEB__PUBLIC_URL=http://localhost:8080 \
  -e DOMOVOI_AGENT_SERVER__PUBLIC_URL=wss://<docker-host>:7421 \
  -v domovoi:/var/lib/domovoi \
  --ulimit nofile=65536:65536 \
  ghcr.io/roastslav/domovoi:latest
```

Copy `setup-link.txt` out again after the restart, because a new start writes a new token. If you forget, the setup page says so when you press "Create account": it names the flag with the address you opened. Remove the container and run it again with the flag; the data volume keeps everything else.

- Port 7420 serves the web UI and the API. Put it behind a reverse proxy with TLS before you expose it beyond your network.
- Port 7421 is where agents connect. They pin the hub's certificate, so it needs no proxy.

## Compose

[`deploy/compose/hub.yml`](https://github.com/RoastSlav/domovoi/blob/main/deploy/compose/hub.yml) is the same setup for Compose:

```sh
curl -fsSLO https://raw.githubusercontent.com/RoastSlav/domovoi/main/deploy/compose/hub.yml
docker compose -f hub.yml up -d
docker compose -f hub.yml logs hub | grep -A1 setup
```

The image is `latest` unless you name a release: put its version in the variable, as the update banner's Docker command does, and use it in front of every Compose command that follows.

```sh
DOMOVOI_IMAGE_TAG=0.9.9 docker compose -f hub.yml pull && DOMOVOI_IMAGE_TAG=0.9.9 docker compose -f hub.yml up -d
```

## The data volume

Everything the hub keeps is in `/var/lib/domovoi`:

- `hub.db`, the database, with automatic backups in `backups/` before each migration;
- `secret.key`, which encrypts the secrets you save in the web UI;
- `tls/`, the certificate agents have pinned.

Keep the volume when you upgrade or recreate the container. Without `secret.key`, saved secrets cannot be read and must be entered again. Without `tls/`, every agent has to enroll again. See [Backups](../reference/backup.md).

## Addresses

Until you set them, the setup link and chat links point at `http://127.0.0.1:7420`, and enroll commands at `wss://domovoi:7421`. Set the web address in the first run or on the Settings page, and the agent address on the Settings page. To pin them in the deployment instead, set `DOMOVOI_WEB__PUBLIC_URL` and `DOMOVOI_AGENT_SERVER__PUBLIC_URL`; the UI then shows them read-only.

The image sets `DOMOVOI_WEB__BIND=0.0.0.0:7420` and `DOMOVOI_AGENT_SERVER__BIND=0.0.0.0:7421`, so both listeners are reachable through the published ports.

## Watching the Docker host

The hub image has no agent in it. To watch the machine Docker runs on, run the [agent container](container-agent.md) next to it, or [install the agent](binary.md#install-an-agent) on the host.

## Building from source

The `Dockerfile` at the repository root builds the same image from source, with the web UI embedded:

```sh
docker build -t domovoi .
```

## Next

- [Upgrading and uninstalling](upgrading.md)
- [Advanced: config as code](config-as-code.md), to manage the hub from a mounted `hub.toml` or environment variables.
