# Declarative workflow

    pdnsmith zone dump example.org > example.org.json
    $EDITOR example.org.json
    pdnsmith zone plan example.org.json --prune
    pdnsmith zone apply example.org.json --prune

```json
{
  "name": "example.org.",
  "rrsets": [
    { "name": "www", "type": "A", "ttl": 300,
      "records": [ { "content": "192.0.2.10" }, { "content": "192.0.2.11", "disabled": true } ] },
    { "name": "@", "type": "MX", "ttl": 3600,
      "records": [ { "content": "10 mail.example.org" } ] }
  ]
}
```

- A missing `ttl` means 3600.
- Omitting `comments` leaves existing comments alone.
- SOA is ignored unless `--include-soa` is given.
- Without `--prune` nothing is deleted. Apex SOA and NS are never pruned.
- All changes go in one PATCH request, so the server applies them together.
- In CI use `--yes`. `--dry-run` prints the exact request.
- Records changed by someone else between plan and apply are overwritten.

## 👤 Author
        
[Hadi Cahyadi](mailto:cumulus13@gmail.com)
    

[![Buy Me a Coffee](https://www.buymeacoffee.com/assets/img/custom_images/orange_img.png)](https://www.buymeacoffee.com/cumulus13)

[![Donate via Ko-fi](https://ko-fi.com/img/githubbutton_sm.svg)](https://ko-fi.com/cumulus13)
 
[Support me on Patreon](https://www.patreon.com/cumulus13)