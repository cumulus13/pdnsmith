# Security policy

Report vulnerabilities privately through GitHub Security Advisories, not public issues.

## Design notes

- The API key is marked sensitive, never logged, and redirects are refused.
- Private keys and TSIG secrets are hidden unless explicitly requested, and redacted in `--dry-run`.
- `zone`, `dnssec` and similar destructive commands ask for confirmation.
- Prefer HTTPS or an SSH tunnel; the PowerDNS webserver itself speaks plain HTTP.
- Passing `--api-key` on the command line exposes it to other local users and shell history.
- The `api` command prints responses unfiltered, including secrets.

## 👤 Author
        
[Hadi Cahyadi](mailto:cumulus13@gmail.com)
    

[![Buy Me a Coffee](https://www.buymeacoffee.com/assets/img/custom_images/orange_img.png)](https://www.buymeacoffee.com/cumulus13)

[![Donate via Ko-fi](https://ko-fi.com/img/githubbutton_sm.svg)](https://ko-fi.com/cumulus13)
 
[Support me on Patreon](https://www.patreon.com/cumulus13)