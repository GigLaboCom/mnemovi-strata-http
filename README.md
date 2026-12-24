# mnemovi-strata-http

`strata-http`, an OpenAI-compatible HTTP server over [Strata](https://github.com/Niko1221/Strata)'s
engine: one Rust binary that starts `strata --serve` and speaks its line
protocol. No Python at run time. It is being built as the local companion of
MnemoVi, and serves any client that speaks OpenAI's API. A proof of concept, and
not a project of Strata's authors.

```text
client ──HTTP──▶ strata-http ──stdin/stdout──▶ strata --serve ──▶ GPU
```

The server itself is [mnemovi-basalt-http](https://github.com/GigLaboCom/mnemovi-basalt-http),
used here as a library: the two engines speak the same protocol. Its README says
what is answered, what is refused and how the card is shared with other
programs; here is what differs.

- **Strata takes every prompt as token ids**, so the model's `tokenizer/` folder
  is named in the configuration.
- **Pictures are read beside the engine**, by Strata's `strata-vision` with the
  model's vision encoder (an `mmproj` GGUF), when the configuration names it as
  `reader` and the engine is started with `--vision`. The reader starts before
  the engine, reads a request's pictures between two answers, never while the
  card is busy with one, and ends with the engine. Without a reader a request
  with a picture is refused.
- **No JSON schema.** The engine has no grammar, so `response_format` other than
  `text` is refused.
- **What a request leaves out** (`top_p`, `top_k`, `min_p`) is the engine's own
  default; `temperature` is 1.

`/v1/status` names the computer too (`machine`: a salted hash of its id, its
host name and its addresses), so that an app tells "this computer" from another
one; basalt-http's README says how the hash is made and gives a test vector.

## What it runs

One chat format is written here, Qwen4's; a pack with another chat template is
refused at the start. That has been run on two machines:

- Qwen4-35B-A3B (Unsloth's UD-IQ4_XS) on an RTX 5070 Ti 16 GB, with the engine of
  [alesha-pro/Strata](https://github.com/alesha-pro/Strata) at `3c7556d`.
- Qwen4-35B-A3B Compact on a MacBook with an M3 Pro and 36 GB (macOS 27.3,
  2026-12-20), with Strata 0.2.36's own Metal engine 0.1.87: text only, 40
  tokens a second. Loading, unloading, a stream cut short, four requests at once
  and the end with the program that started it were tried. The server was built
  on that Mac: the program of a release has not been run with a model there, nor
  have pictures been read through it.

Strata's other models, such as Qwen3.8-Flash-Next and Qwen3.6-35B-A3B, need
their chat formats written and checked first. **They do not work yet.** AMD cards
and Intel Arc have not been tried.

## Get it

|                                  |                                                                                                                                             |
| -------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| Linux, x86-64                    | [strata-http-linux-x64.tar.gz](https://github.com/GigLaboCom/mnemovi-strata-http/releases/latest/download/strata-http-linux-x64.tar.gz)     |
| Windows, x86-64                  | [strata-http-windows-x64.zip](https://github.com/GigLaboCom/mnemovi-strata-http/releases/latest/download/strata-http-windows-x64.zip)       |
| macOS 15 or newer, Apple silicon | [strata-http-macos-arm64.tar.gz](https://github.com/GigLaboCom/mnemovi-strata-http/releases/latest/download/strata-http-macos-arm64.tar.gz) |

One program, nothing to install beside it. The engine is built from
[its source](https://github.com/alesha-pro/Strata), or on a Mac comes with
[Strata](https://github.com/Niko1221/Strata) itself, and the model comes apart
from both.

```sh
curl -LO https://github.com/GigLaboCom/mnemovi-strata-http/releases/latest/download/strata-http-linux-x64.tar.gz
curl -LO https://github.com/GigLaboCom/mnemovi-strata-http/releases/latest/download/SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS
tar -xzf strata-http-linux-x64.tar.gz
```

`gh attestation verify strata-http-linux-x64.tar.gz --repo GigLaboCom/mnemovi-strata-http`
shows that the file was built here, from which commit. When GitHub had no Mac for
a release, its notes say so, and give the command that shows what was done here
with the Mac's program instead. The Windows programs are not signed, so
SmartScreen asks before the first start.

The Mac's program is signed with a Developer ID and notarized by Apple. A browser
marks what it downloads, and macOS checks a marked program at its first start:
that start needs the network, because a bare program cannot carry Apple's ticket
and the Mac asks Apple for it. `curl` leaves no mark. On a Mac the sums are
checked with `shasum -a 256 --check --ignore-missing SHA256SUMS`.

`release.json` names the release's files with their sizes and sums, for a
program that installs them. It is signed as
[mnemovi-basalt-http](https://github.com/GigLaboCom/mnemovi-basalt-http#get-it)'s
is. MnemoVi does not install this server yet.

## Run

```sh
strata-http --config strata.run.json     # http://127.0.0.1:8090/v1
```

```json
{
  "exe": "/opt/strata/bin/strata",
  "args": [
    "--pack",
    "/models/qwen4/pack-trunk40",
    "--native",
    "/models/qwen4/Qwen4-35B-A3B-UD-IQ4_XS-trunk40.gguf",
    "--ple-gguf",
    "/models/qwen4/Qwen4-35B-A3B-UD-IQ4_XS-00002-of-00002.gguf",
    "--kv",
    "int8",
    "--max-context",
    "16384",
    "--vram-elastic"
  ],
  "cwd": "/opt/strata",
  "tokenizer": "/models/qwen4/pack-trunk40/tokenizer",
  "engine_ready_s": 900,
  "model_name": "Qwen4-35B-A3B"
}
```

`--vram-elastic` is what `POST /v1/vram` needs (NVIDIA only).

With pictures, the engine's `args` get `--vision` and the configuration a
`reader`:

```json
  "reader": {
    "exe": "/opt/strata/bin/strata-vision",
    "mmproj": "/models/qwen4/mmproj-F16.gguf",
    "gpu": true,
    "max_tokens": 1024,
    "ready_s": 300
  }
```

| key          | default                                |                                                                                                                                             |
| ------------ | -------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| `exe`        |                                        | Strata's `strata-vision`, built from the same source as the engine                                                                          |
| `mmproj`     |                                        | the model's vision encoder; Qwen4's is `mmproj-F16.gguf` of [unsloth/Qwen4-35B-A3B-GGUF](https://huggingface.co/unsloth/Qwen4-35B-A3B-GGUF) |
| `gpu`        | off                                    | read on the card; off, on the processor                                                                                                     |
| `max_tokens` | 1024 on the card, 300 on the processor | the most rows a picture becomes; a larger one is scaled down                                                                                |
| `env`        | none                                   | the reader's own environment, such as where its CUDA libraries are                                                                          |
| `ready_s`    | 300                                    | how long its start may take                                                                                                                 |

Paths of the configuration are taken from `cwd` when they are not whole: the
reader runs in a folder of its own, so it is given them whole. The engine reads
no space in the path of a picture's rows: where the temporary folder has one (a
Windows user called "John Smith"), the rows go through a folder made in `cwd`,
so the engine's `cwd` should be one the server may write to.

| option                 | environment              | default          |                                                                              |
| ---------------------- | ------------------------ | ---------------- | ---------------------------------------------------------------------------- |
| `--config`             | `STRATA_HTTP_CONFIG`     |                  | the run configuration                                                        |
| `--bind`               | `STRATA_HTTP_BIND`       | `127.0.0.1:8090` | any address but loopback needs a key or `--access`                           |
|                        | `STRATA_HTTP_API_KEY`    | none             | asked for as `Authorization: Bearer …`; an admin                             |
| `--access`             | `STRATA_HTTP_ACCESS`     | none             | who may use it: see [In a company network](#in-a-company-network)            |
| `--allow`              | `STRATA_HTTP_ALLOW`      | all              | the only addresses requests are taken from, comma-separated; loopback always |
| `--queue`              | `STRATA_HTTP_QUEUE`      | 16               | requests that may wait                                                       |
| `--queue-wait`         | `STRATA_HTTP_QUEUE_WAIT` | 120              | seconds one may wait                                                         |
| `--unloaded`           | `STRATA_HTTP_UNLOADED`   | off              | start without the model                                                      |
| `--until-stdin-closes` |                          | off              | stop when standard input closes, for a program that starts this one          |
| `--update`             | `STRATA_HTTP_UPDATE`     | `auto`           | a newer version: `auto`, `notify` or `off`; see [Updates](#updates)          |

Measured on the RTX 5070 Ti, with the drafter (`--mtp`) and a context of 16384
(2026-12-20, one run): load 64 to 71 s, 15.1 GB of the card in use; 2.5 or 3.5
GB lent in 0.01 s, all of it back in 0.2 s; unload 3.6 s; 256 tokens in 1.3 to
1.7 s.

## Updates

The server keeps itself up to date, as
[basalt-http](https://github.com/GigLaboCom/mnemovi-basalt-http#updates) does,
whose README has the whole of it. A few minutes after its start and then once a
day it asks GitHub for this repository's newest `release.json`. The request says
nothing of the server or the computer, but GitHub sees the address it comes from.
A newer version is taken only if a key built into the program signed it. It is
installed when nobody has asked for anything for ten minutes, and the server goes
on with the same arguments and the model as it was. If the new version does not
get that far, the one before it, kept as `strata-http.previous`, is put back.

`--update notify` only tells of a newer version, in the log and in `/v1/status`;
`--update off` asks nobody, and neither does a server started with
`--until-stdin-closes`.

```sh
strata-http update --check   # exit code 1: there is a newer version
strata-http update           # install it now; restart a running server yourself
```

The program replaces its own file, so the user it runs as must be able to write
the folder it lies in. Where it cannot, as in `/usr/local/bin`, the server only
tells, as with `notify`.

## In a company network

One machine with the card, for the people on a list. None of it is on unless
asked for.

```sh
sudo -u strata strata-http access add anna --file /etc/mnemovi/access.json
sudo -u strata strata-http access add boris --admin --file /etc/mnemovi/access.json
sudo -u strata strata-http access remove anna --file /etc/mnemovi/access.json
sudo -u strata strata-http access list --file /etc/mnemovi/access.json
```

`access add` prints the token once, with the line to paste into MnemoVi
(`--address host:port` where the host name is not how people reach it). The
file keeps only the tokens' SHA-256, for its owner's eyes; the server reads it
again when it changes, so `remove` needs no restart. A client sends
`Authorization: Bearer <token>`, or Basic with the name and the token.

A `user` asks (`/v1/chat/completions`, `/v1/models`, `/v1/status`); only an
`admin`, and the key, load, unload and lend the card, so that no one person
unloads the model for everyone (403 for the others). `--allow
192.168.1.0/24,fd00::/8` takes requests from those addresses only; loopback
always. The log names who asked, never the token.

```ini
# /etc/systemd/system/strata-http.service
[Unit]
Description=strata-http
After=network-online.target

[Service]
User=strata
# STRATA_HTTP_API_KEY=…, an administrator's own key; mode 0600
# STRATA_HTTP_UPDATE=notify, where the program is not to replace itself
EnvironmentFile=/etc/mnemovi/strata-http.env
ExecStart=/opt/strata-http/strata-http --config /opt/strata-http/strata.run.json --bind 0.0.0.0:8090 --access /etc/mnemovi/access.json --allow 192.168.1.0/24
Restart=on-failure

[Install]
WantedBy=multi-user.target
```

For updates the folder `/opt/strata-http` belongs to the service's user, by
`sudo chown strata: /opt/strata-http`, and a unit with `ProtectSystem=` names it
in `ReadWritePaths=`. `Restart=on-failure` is what brings the old version back
after a crash of a new one.

Without HTTPS a token crosses the network in plain text: for HTTPS put Caddy in
front (`reverse_proxy 127.0.0.1:8090`, with `--bind 127.0.0.1:8090`).

## How it is made

`src/main.rs` is the options, `src/pack.rs` the tokenizer's folder; the rest is
the library, pinned by its commit in `Cargo.toml`. `tests/http.rs` runs the
program over HTTP with a fake engine: no GPU, no model.
`tests/fixtures/qwen4.json` holds dialogues and the ids Strata's own reference
tokenizer makes of them (`scripts/fixtures.py`).

```sh
cargo build --release   # target/release/strata-http
cargo test
STRATA_HTTP_TEST_TOKENIZER=/models/qwen4/pack-trunk40/tokenizer cargo test -- --ignored   # no GPU either
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

A tag `vX.Y.Z` that is the version in `Cargo.toml` builds the release
(`.github/workflows/release.yml`) and leaves it as a draft, whose `release.json`
a person signs before publishing it. The Mac's program is signed and notarized on
the way by `scripts/sign-macos.sh`, with the secrets of the environment
`releases`, which only tags may use; without them the tag's release is not made.
The workflow run by hand on a branch leaves that program unsigned. The Mac's
tests run there too, and not on every push.

GitHub does not always have a Mac. It then marks the run as failed, but the draft is
there with the other systems, and `scripts/release.sh status X.Y.Z` says what is next. The Mac's
program can be built on any Mac with Apple silicon and handed over, or the release
goes out without it.

```sh
git checkout vX.Y.Z
scripts/macos/build.sh ../built           # its tests, then the program; no secret is needed
scripts/release.sh hand-over ../built     # to the draft; the workflow signs, notarizes and packs it
scripts/release.sh check X.Y.Z            # on a Mac: it starts, and Apple knows it
```

## Licence

MIT, see [LICENSE](LICENSE); as are Strata and Basalt, whose notices are in
[THIRD_PARTY_LICENSES](THIRD_PARTY_LICENSES) beside llama.cpp's and Qwen's. The
engine and the model are not included: get Strata from its own releases, and
mind the model's own licence.
