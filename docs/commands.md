# Command reference

Run `pdnsmith <command> --help` for every flag.

## Global flags

`--url --api-key --api-key-file --server-id -P/--profile --config --timeout --retries`
`--insecure --ca-cert -o/--output table|json|plain --dry-run -y/--yes -v/--verbose`

## Server

    doctor
    server list | show | config | stats [--name NAME]
    search QUERY [--max N] [--type all|zone|record|comment]
    cache flush DOMAIN
    metrics
    api METHOD PATH [-d JSON|@file|@-]

## Zones

    zone list [--filter TEXT]
    zone show ZONE
    zone create ZONE [--kind native|primary|secondary|producer|consumer] [--ns a,b]
                     [--primary ip,ip] [--dnssec] [--account X] [--catalog ZONE]
                     [--soa-edit X] [--soa-edit-api X] [--api-rectify true] [--nsec3param X]
    zone update ZONE [same property flags]
    zone delete ZONE
    zone export ZONE
    zone import ZONE FILE [--kind KIND]
    zone notify ZONE | retrieve ZONE [--primary IP] | rectify ZONE
    zone dump ZONE | plan FILE | apply FILE [--prune] [--include-soa]

## Records

    record list ZONE [--name N] [--type T]
    record add|set|remove ZONE NAME TYPE CONTENT... [--ttl S] [--raw] [--compat]
    record delete|enable|disable ZONE NAME TYPE
    record comment ZONE NAME TYPE (TEXT | --clear) [--account X]

Names may be `@`, relative (`www`) or absolute (`www.example.org.`).
Unless `--raw` is given, TXT values are quoted and split at 255 bytes, and host names
in CNAME, NS, PTR, ALIAS, DNAME, MX and SRV get a trailing dot.

    pdnsmith record set example.org @ MX "10 mail.example.org"
    pdnsmith record add example.org @ TXT "v=spf1 mx -all"

## DNSSEC

    dnssec list ZONE | ds ZONE | enable ZONE | disable ZONE
    dnssec show ZONE ID [--show-private]
    dnssec add ZONE [--type csk|ksk|zsk] [--algorithm A] [--bits N] [--inactive] [--unpublished]
    dnssec import ZONE FILE [--type T] [--inactive]
    dnssec activate|deactivate|publish|unpublish|delete ZONE ID

## Metadata, TSIG, autoprimaries

    metadata list ZONE | get ZONE KIND | delete ZONE KIND
    metadata set|add ZONE KIND VALUE...
    tsig list | show ID [--show-secret] | delete ID
    tsig create NAME [--algorithm hmac-sha256] [--key-file F]
    tsig update ID [--name N] [--algorithm A] [--key-file F]
    autoprimary list | add IP NAMESERVER [--account X] | delete IP NAMESERVER

## Views and networks (5.0+)

    view list | show VIEW | add VIEW ZONE..VARIANT | remove VIEW ZONE..VARIANT
    network list | show CIDR | set CIDR VIEW | unset CIDR

## Exit codes

| Code | Meaning |
|---|---|
| 0 | success |
| 1 | other error |
| 2 | usage or configuration |
| 3 | authentication (401/403) |
| 4 | not found |
| 5 | conflict or rejected data (409/422) |
| 6 | network or TLS |
| 7 | aborted |

## 👤 Author
        
[Hadi Cahyadi](mailto:cumulus13@gmail.com)
    

[![Buy Me a Coffee](https://www.buymeacoffee.com/assets/img/custom_images/orange_img.png)](https://www.buymeacoffee.com/cumulus13)

[![Donate via Ko-fi](https://ko-fi.com/img/githubbutton_sm.svg)](https://ko-fi.com/cumulus13)
 
[Support me on Patreon](https://www.patreon.com/cumulus13)