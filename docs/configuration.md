# Configuration

Default file: `$XDG_CONFIG_HOME/pdnsmith/config.toml`, `%APPDATA%\pdnsmith\config.toml`
or `~/.config/pdnsmith/config.toml`. `pdnsmith profile path` prints it.

```toml
default_profile = "lab"

[profiles.lab]
url = "http://127.0.0.1:8081"
api_key_file = "/home/me/.config/pdnsmith/lab.key"

[profiles.prod]
url = "https://pdns.example.net"
server_id = "localhost"
api_key_command = ["pass", "show", "dns/prod-api-key"]
timeout = 60
ca_cert = "/etc/ssl/internal-ca.pem"
# insecure = false
```

`api_key = "..."` also works; protect the file with `chmod 600`.
`api_key_command` is executed directly, without a shell. Use only config files you trust.

## Precedence

Command line flags and environment variables, then the profile, then defaults.

| Flag | Environment |
|---|---|
| `--url` | `PDNS_API_URL` |
| `--api-key` | `PDNS_API_KEY` |
| `--server-id` | `PDNS_SERVER_ID` |
| `--profile` | `PDNS_PROFILE` |
| `--config` | `PDNSMITH_CONFIG` |

`HTTPS_PROXY`, `HTTP_PROXY` and `NO_PROXY` are honoured by the HTTP library.
Note that a key from the environment also applies when `--profile` selects another server.

## 👤 Author
        
[Hadi Cahyadi](mailto:cumulus13@gmail.com)
    

[![Buy Me a Coffee](https://www.buymeacoffee.com/assets/img/custom_images/orange_img.png)](https://www.buymeacoffee.com/cumulus13)

[![Donate via Ko-fi](https://ko-fi.com/img/githubbutton_sm.svg)](https://ko-fi.com/cumulus13)
 
[Support me on Patreon](https://www.patreon.com/cumulus13)