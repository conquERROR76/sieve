# Sieve — Geliştirici ve Ajan Rehberi (v1 Rust)

Sürücüsüz, anti-cheat dostu (`WinDivert` yok), Rust (`tokio`) Windows Servisi + hafif Win32 Tray / WebView2 Kontrol Paneli + Inno Setup 6 kurulumlu yerel DPI & DNS geçidi.

## Mimari ve Temel Kurallar

- **Workspace:** `Cargo.toml` → `crates/sieve-core`, `crates/sieve-service`, `crates/sieve-ui`.
- **Evrensel Silme Kuralı:** Kullanıcı onayı olmadan PC'den veya repodan dosya/klasör/önbellek **silinmez**.
- **Sıfır child shell süreci (Bitdefender temiz):** Rust çalışma zamanında `netsh.exe`, `schtasks.exe`, `powershell.exe`, `cmd.exe`, `sc.exe` **kesinlikle çağrılmaz**. Doğrudan Win32/COM API'leri kullanılır (`SetInterfaceDnsSettings`, `DnsFlushResolverCache`, `HNetCfg.FwPolicy2`, Windows SCM, Toolhelp32).
- **Kripto sağlayıcı:** `ring` (`aws-lc-rs` / OpenSSL kullanılmaz; CMake/NASM gerekmez).
- **PE Hijyeni:** `winresource` ile `assets/sieve.ico`, `assets/*.manifest` ve tam `VERSIONINFO` gömülür. UPX / packer / obfuscator **kullanılmaz**.

## Doğrulanmış Turkcell Superonline ve Güvenlik Bulguları

- **Varsayılan TLS strateji sırası (`crates/sieve-core/src/strategies.rs`):** `tlsrec` → `tlsrec_mid` → `tlsrec_hdr` → `tlsrec_pos0` → `tlsrec_ver` → `recfrag` → `multi` → `tlsrec_2byte` → `frag`. `oob`/`oob2` varsayılan olarak kapalıdır (yalnız `Strong` modda ve Hotspot dışı yerel trafikte).
- **Sıkı ServerHello doğrulaması:** Hem canlı proxy (`sni_proxy.rs`) hem `test_domain()` yalnızca `first_reply[0] == 0x16` yanıtını başarı sayar (`0x15` TLS Alert asla kabul edilmez).
- **DoH listesi (`crates/sieve-core/src/doh.rs`):** Yalnız IP tabanlı RFC 8484 uç noktaları (`8.8.8.8`, `1.1.1.1`, `8.8.4.4`, `1.0.0.1`, `94.140.14.140`, `94.140.14.141`, opsiyonel AdGuard Reklam Engel `94.140.14.14` ve OpenDNS `208.67.222.222`). `9.9.9.9` timeout verdiği için otomatik listeye eklenmez.
- **Canlı sistem güvenliği:** Otomatik testlerde kullanıcının canlı Windows DNS, PAC, Firewall veya Servis ayarlarına onaysız dokunulmaz (`--self-test` ephemeral `:15353`, `:18443`, `:18080` portlarında çalışır).

## Doğrulama Komutları

```powershell
cargo test --workspace
cargo build --release --workspace
.\target\release\sieve-service.exe --list-adapters
.\target\release\sieve-service.exe --ping-doh
.\target\release\sieve-service.exe --health-check
.\target\release\sieve-service.exe --test discord.com roblox.com www.mediafire.com gofile.io api.gofile.io
.\target\release\sieve-service.exe --self-test
.\target\release\sieve-ui.exe --version
.\installer\build-installer.ps1
```

## Dosya Haritası

- `crates/sieve-core/src/paths.rs` — `%ProgramData%\Sieve` / portable yollar, atomik `MoveFileExW` yazıcı
- `crates/sieve-core/src/config.rs` — `SieveConfig`, ISS profilleri, modlar, topluluk paketleri, `suggest_root_domain`
- `crates/sieve-core/src/matcher.rs` — Wildcard `DomainMatcher` + Anti-cheat/Banka/e-Devlet `ExclusionShield`
- `crates/sieve-core/src/strategies.rs` — Üst domain miraslı `StrategyStore` ve ISS strateji sıralaması
- `crates/sieve-core/src/doh.rs` — HTTP/2 `rustls` DoH istemcisi, ping testi, sıkı IPv4/IPv6 SSRF filtresi
- `crates/sieve-core/src/tls_parser.rs` — Çok kayıtlı ML-KEM ClientHello birleştirici ve SNI ayrıştırıcı
- `crates/sieve-core/src/dns_server.rs` — Async UDP/TCP IPv4+IPv6 mini DNS, Firefox DoH canary, zehirlenme algılayıcı
- `crates/sieve-core/src/sni_proxy.rs` — 9 güvenli TLS + 4 HTTP stratejili async proxy, paralel yarış, dual-stack fallback
- `crates/sieve-core/src/connect_proxy.rs` — HTTP CONNECT + SOCKS5 + dinamik `/sieve.pac` (Akıllı Otomatik fail-open)
- `crates/sieve-core/src/win_net.rs` — Win32 `SetInterfaceDnsSettings`, `FwPolicy2` COM, PAC yedeği, Toolhelp32 çakışma tarayıcı, `NotifyIpInterfaceChange`
- `crates/sieve-core/src/diagnostics.rs` — 3 sn Sağlık Taraması, Eksik CDN Yakalayıcı, ephemeral `--self-test`
- `crates/sieve-core/src/ipc.rs` — SDDL korumalı Named Pipe (`\\.\pipe\SieveControl`)
- `crates/sieve-core/src/engine.rs` — Motor yaşam döngüsü ve IPC işleyici
- `crates/sieve-service/src/main.rs` — Windows Servisi (`PRESHUTDOWN`) + CLI modları + pure SCM kurulum
- `crates/sieve-ui/src/main.rs` — Hafif Win32 tray (~2 MB) + kapanınca RAM'den çıkan WebView2 arayüzü
- `crates/sieve-ui/ui/index.html` — 5 sekmeli koyu temalı çevrimdışı kontrol paneli
- `installer/Sieve.iss` & `installer/build-installer.ps1` — Inno Setup 6 `SieveSetup.exe` paketleyici
- `docs/SIGNPATH.md` — Ücretsiz SignPath Foundation + Bitdefender temiz dağıtım rehberi
