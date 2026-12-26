# pdnsmith

A robust command line client for the [PowerDNS Authoritative HTTP API](https://doc.powerdns.com/authoritative/http-api/).

## Features

- Zones, records, DNSSEC, metadata, TSIG, autoprimaries, views, networks, search, statistics, cache and metrics
- Declarative `zone dump` / `plan` / `apply`, sent as one atomic PATCH
- `--dry-run`, confirmations for destructive actions, stable exit codes
- Profiles, key files and secret manager commands
- Table, JSON and tab separated output; shell completions and man page
- `api` command for any endpoint without a dedicated subcommand

## Quick start

```bash
cargo install pdnsmith
export PDNS_API_URL=http://127.0.0.1:8081
read -rs PDNS_API_KEY && export PDNS_API_KEY

pdnsmith doctor
pdnsmith zone create example.org --ns ns1.example.org,ns2.example.org
pdnsmith record add example.org www A 192.0.2.10 --ttl 300
pdnsmith record list example.org
```

The server needs `api=yes`, `api-key=...`, `webserver=yes` and a suitable `webserver-allow-from`.

## Documentation

- [Installation](docs/installation.md)
- [Configuration](docs/configuration.md)
- [Command reference](docs/commands.md)
- [Declarative workflow](docs/declarative.md)
- [Security policy](SECURITY.md)

## Compatibility

Written against the current API documentation (PowerDNS Authoritative 5.x).
`record add/remove` use `EXTEND`/`PRUNE`, available from 4.9.12 and 5.0.2; add `--compat` for older servers.
Views and networks need 5.0 or later.

## License

MIT

## 👤 Author
        
[Hadi Cahyadi](mailto:cumulus13@gmail.com)
    

[![Buy Me a Coffee](https://www.buymeacoffee.com/assets/img/custom_images/orange_img.png)](https://www.buymeacoffee.com/cumulus13)

[![Donate via Ko-fi](https://ko-fi.com/img/githubbutton_sm.svg)](https://ko-fi.com/cumulus13)
 
[Support me on Patreon](https://www.patreon.com/cumulus13)
