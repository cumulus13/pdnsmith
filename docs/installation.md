# Installation

## crates.io

    cargo install pdnsmith

Requires Rust 1.88 or newer and a C compiler (used by the TLS library).

## Prebuilt binaries

Download the archive for your platform from GitHub Releases and verify it:

    sha256sum -c SHA256SUMS --ignore-missing

Targets: Linux (x86_64, aarch64; glibc and musl), macOS (Intel, Apple Silicon), Windows (x86_64, arm64).

## From source

    cargo build --release
    ./target/release/pdnsmith --help

## Shell completions and man page

    pdnsmith completions bash > ~/.local/share/bash-completion/completions/pdnsmith
    pdnsmith completions zsh  > "${fpath[1]}/_pdnsmith"
    pdnsmith completions fish > ~/.config/fish/completions/pdnsmith.fish
    pdnsmith man > ~/.local/share/man/man1/pdnsmith.1

## 👤 Author
        
[Hadi Cahyadi](mailto:cumulus13@gmail.com)
    

[![Buy Me a Coffee](https://www.buymeacoffee.com/assets/img/custom_images/orange_img.png)](https://www.buymeacoffee.com/cumulus13)

[![Donate via Ko-fi](https://ko-fi.com/img/githubbutton_sm.svg)](https://ko-fi.com/cumulus13)
 
[Support me on Patreon](https://www.patreon.com/cumulus13)