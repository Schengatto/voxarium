# Voxarium in a container

For a computer without a screen, such as a home server or a mini PC with Linux. It generates the voices, and the other computers, phones and agents
of the network use them. On your own Windows or Linux PC the normal program is simpler and uses the graphics card better.

## Start it

Save [compose.yaml](../compose.yaml) in an empty folder and, next to it, a file named `.env` with the address of the server:

```sh
VOXARIUM_ADDRESS=192.168.1.20:8766
VOXARIUM_MEMORY=4g
```

```sh
docker compose up -d
docker compose exec voxarium voxarium network
```

The second command prints the link with the key. Open it in a browser, accept the terms, and choose a model: Voxarium suggests one that fits the
memory you gave it. The same command prints the instructions for the agents. Anyone with the key can use your voices and change the models.

## Resources

The container itself costs almost nothing. The model decides what you need:

| Model | Memory for the container |
|---|---|
| Pocket TTS | 2 GB |
| ZONOS3 Mini | 4 GB |
| Qwen3-TTS 1.7B, VoxCPM2 | 6 GB or more. Slow without a graphics card |

- The model is loaded with the first line, and leaves the memory after ten minutes without work.
- To limit the processors add `cpus: 4` to the service. Voxarium uses only those.
- The image is small because it has no models. They are in the `data` volume, with your voices, and stay when the container is replaced. Plan 1 to
  10 GB.

## Graphics card

Experimental: nobody has tried it on a real card yet. It works only with Docker on Linux, and VoxCPM2 full may need more than this. Use the image
`ghcr.io/schengatto/voxarium:latest-gpu` and add to the service:

```yaml
    # AMD and Intel
    devices: ["/dev/dri:/dev/dri"]
    group_add: ["<number of the render group: getent group render>"]
```

```yaml
    # NVIDIA, with the NVIDIA Container Toolkit installed on the host
    gpus: all
    environment:
      NVIDIA_DRIVER_CAPABILITIES: all
```

Docker Desktop on Windows and Mac does not give Vulkan to the containers, so there Voxarium uses only the processor.

## Update

```sh
docker compose pull && docker compose up -d
```

The button that updates the program from inside is off in a container.

## Safety

- The program runs as a normal user, on a read-only system, without privileges. It writes only in `/data`.
- The connection is not encrypted. Use it on a network you trust or through a VPN, and never open port 8766 on the router.
- Docker opens its ports in front of firewalls such as `ufw`. To answer only the server itself, for example behind a proxy with HTTPS, write
  `127.0.0.1:8766:8766` in `ports`.
- With some configurations Docker hides the real address of who connects, so the check that accepts only private networks can't work: the key is
  what protects you. To choose it, set `VOXARIUM_KEY`, at least 20 letters and digits.
- To use a folder instead of the volume, give it to the user of the container first: `sudo chown 10001:10001 <folder>`.

## Build it yourself

```sh
mkdir package && tar xzf voxarium-linux.tar.gz -C package
docker build --build-context package=package/voxarium -t voxarium .
```

`--build-arg GPU=1` makes the image with the graphics drivers.

Without Docker, `voxarium server` does the same thing on any computer without a screen.
