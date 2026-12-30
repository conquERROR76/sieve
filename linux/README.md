# Sieve Linux v1.1.1 · bykyo

## Türkçe

Ubuntu/Debian, Arch ve Fedora için güncel Rust stable, Cargo, C derleyicisi ve bağlayıcı gerekir. Ubuntu/Debian üzerinde `sudo apt install build-essential`, Arch üzerinde `sudo pacman -S --needed base-devel`, Fedora üzerinde `sudo dnf install gcc make` kullanabilirsiniz. Rust araçlarını dağıtımınızdan veya rustup ile kurun. Depo kökünde çalıştırın.

```sh
cargo test --manifest-path crates/sieve-linux/Cargo.toml
cargo build --release --manifest-path crates/sieve-linux/Cargo.toml
./crates/sieve-linux/target/release/sieve-linux --run
```

**SteamOS / Steam Deck** üzerinde masaüstü modunda uyumlu Linux ikilisini ev dizininden çalıştırın. Sistem bölümünü yazmaya açmanız gerekmez. [Paneli açın](http://127.0.0.1:18090/) ve terminalde yolu yazan anahtarı girin. Varsayılan konumu `~/.local/state/sieve/panel-18090.key`. Her açılışta değişir. Uygulamanızın otomatik proxy ayarına `http://127.0.0.1:18080/sieve.pac` girin veya HTTP CONNECT / SOCKS5 için `127.0.0.1:18080` kullanın. PAC desteklemeyen uygulamalarda proxy'yi elle seçin. Yerel DNS 15353, SNI 18443 ve HTTP 18081 portlarında dinler. Bu mod sistem DNS’ini değiştirmez. DNS yanıtlarıyla otomatik yönlendirme için standart 80/443 portlarını kullanan sistem modu gerekir.

**İsteğe bağlı kurulum** için `sudo sh linux/install.sh` veya otomatik başlatma için `sudo sh linux/install.sh --service` çalıştırın. Servis ayrı bir kullanıcıyla, sistem DNS’ini değiştirmeden çalışır. Anahtarı `sudo cat /var/lib/sieve/panel-18090.key` ile okuyun. Kurulu ikiliyle `sudo sieve-linux --install-service` ve `sudo sieve-linux --uninstall-service` de kullanılabilir. Elle başlattığınız örnekleri kapattıktan sonra `sudo sh linux/uninstall.sh` servisi, birimi ve ikiliyi kaldırır, varsa DNS yedeğini geri yükler. Veriler korunur.

**Sistem DNS’i** için servisi ve aynı portları kullanan diğer örnekleri kapatın. `sudo /usr/local/bin/sieve-linux --system-dns` yalnızca 53, 80 ve 443 kullanılabiliyorsa çalışır. Ağ yöneticisi araçlarının varlığı denetlenir. DNS değişikliği doğrudan `/etc/resolv.conf` üzerinden yapılır. Dosya veya sembolik bağlantı `/etc/resolv.conf.sieve-backup` olarak korunur. Panelden durdurma, SIGINT veya SIGTERM geri yükler. Ani kapanıştan sonra `sudo sieve-linux --restore-dns` kullanın. Dış değişiklik varsa araç üzerine yazmaz. Yönetilen, salt okunur veya bağlama noktası olan dosyalarda proxy modunu tercih edin. systemd-resolved’a doğrudan başvuran uygulamalar bu değişikliği atlayabilir. Root verileri `/var/lib/sieve-root` altındadır.

Kampüs modu anti-cheat istisnalarını devre dışı bırakır. Sanal LAN odası açmak oyun portunu davetlilere açabilir ve UPnP eşlemesi isteyebilir. Davet kodunu gizli tutun. Dışa aktarılan ayarlarda aktarıcı adresi ve özel DNS adresi maskelenir. `***` geçerli yerel değeri korur. Yeni cihazda bu alanları yeniden girin. Arşiv ve günlükleri paylaşmadan önce inceleyin.

## English

Ubuntu/Debian, Arch and Fedora require current stable Rust, Cargo and a C toolchain. Install `build-essential` with apt, `base-devel` with pacman, or `gcc make` with dnf. Install Rust through your distribution or rustup. Run the test, release build and launch commands above from the repository root.

On **SteamOS / Steam Deck**, run a compatible Linux binary from your home directory in Desktop Mode. Leave the system partition read-only. Open the [local panel](http://127.0.0.1:18090/) and enter the key from the file printed at startup, normally `~/.local/state/sieve/panel-18090.key`. The key rotates at startup. Configure the application to use `http://127.0.0.1:18080/sieve.pac` or HTTP CONNECT / SOCKS5 on `127.0.0.1:18080`. The unprivileged defaults are DNS 15353, SNI 18443 and HTTP 18081. Automatic routing through synthetic DNS answers requires system mode on standard ports 80/443.

**Installation** is optional. Run `sudo sh linux/install.sh` or add `--service` to start a restricted systemd service without changing system DNS. Read the service key with `sudo cat /var/lib/sieve/panel-18090.key`. The installed binary also supports `sudo sieve-linux --install-service` and `sudo sieve-linux --uninstall-service`. Stop manually launched instances first. Run `sudo sh linux/uninstall.sh` to stop and remove the service, restore a pending DNS backup and remove the binary. State files are retained.

**System DNS** requires a separate root instance and free ports 53, 80 and 443. Stop the service first. Run `sudo /usr/local/bin/sieve-linux --system-dns`. The helper detects resolvectl and nmcli availability and switches `/etc/resolv.conf` directly. It preserves the original file or symlink as `/etc/resolv.conf.sieve-backup`. Panel stop, SIGINT and SIGTERM restore it. After a crash run `sudo sieve-linux --restore-dns`. External edits prevent automatic restoration. Prefer proxy mode on managed, read-only or bind-mounted setups. Applications querying systemd-resolved directly may bypass this change. Root state lives in `/var/lib/sieve-root`.

Campus mode disables anti-cheat exclusions. Hosting a virtual LAN may expose your game port to invitees and request a UPnP mapping. Keep invite codes private. Exports mask relay and custom DNS URLs. The placeholder `***` preserves existing local values. Re-enter them on a new device. Review diagnostic files and logs before sharing.

### CLI / API

```sh
sieve-linux --run --web-port 18090 --proxy-port 18080 --dns-port 15353
sieve-linux --status
sieve-linux --test discord.com
sieve-linux --health-check
sieve-linux --ping-doh
python3 linux/smoke.py
```

The smoke test launches its own unprivileged instance on the default ports. Stop existing instances before testing. The panel accepts requests only on IPv4 loopback. GET `/api/status` is public locally. Other endpoints require `Authorization: Bearer <panel-key>`. Use GET for config, export-config, logs and vlan/status. Send POST with `Content-Type: application/json` for changes. Use `{}` for actions without arguments. The request limit is 1 MiB. Set `SIEVE_DATA_DIR` or `XDG_STATE_HOME` to change the non-root data location.
