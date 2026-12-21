# SignPath Foundation & Antivirüs (Bitdefender) Temiz Dağıtım Rehberi

Sieve v1 açık kaynak (MIT) bir projedir ve ücretsiz **SignPath Foundation** kod imzalama programına uygundur. Bu belge, GitHub'da yayınlandıktan sonra 2 aşamalı imzalama akışını ve sıfır yanlış alarm (false positive) sürecini açıklar.

## 1. Sieve v1'de Uygulanan Bitdefender-Temiz Tasarım İlkeleri

- **Sıfır shell/LoLBin çağrısı:** Çalışma zamanında `netsh.exe`, `schtasks.exe`, `powershell.exe`, `cmd.exe` veya `sc.exe` **kesinlikle çalıştırılmaz**.
- **Yerleşik Windows API'leri:** DNS için `iphlpapi.dll` (`SetInterfaceDnsSettings`, `LoadLibraryExW` + `LOAD_LIBRARY_SEARCH_SYSTEM32`), önbellek için `dnsapi.dll` (`DnsFlushResolverCache`), güvenlik duvarı için COM `HNetCfg.FwPolicy2`, servis yönetimi için Windows SCM API, çakışma taraması için Toolhelp32 API kullanılır.
- **Standart servis + yetkisiz arayüz:** `sieve-service.exe` yalnızca kurulumda tek seferlik UAC ile Windows Servisi olarak kurulur (`PRESHUTDOWN` kancası dahil). `sieve-ui.exe` normal kullanıcı (`asInvoker`) yetkisiyle çalışır.
- **Symlink / LPE koruması:** `%ProgramData%\Sieve` dizini yalnızca `admins-full system-full` (`D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)`) ACL ile kurulur ve çalışma zamanında `SetNamedSecurityInfoW` ile yeniden sertleştirilir; tüm dosya yazımları Win32 `FILE_ATTRIBUTE_REPARSE_POINT` kontrolünden geçer.
- **Packer / obfuscator yok ve yol anonimleştirme:** UPX veya gizleme kullanılmaz; release derlemelerde `RUSTFLAGS="--remap-path-prefix=..."` ve `strip = "debuginfo"` ile geliştirici dosya yolları PE ikililerinden temizlenir.
- **Tam PE kimlik bilgileri:** Her iki çalıştırılabilir dosyada `VERSIONINFO`, Windows 10/11 `app.manifest` ve çok boyutlu `sieve.ico` gömülüdür.
- **Varsayılan `OOB` kapalı:** TCP Urgent (`MSG_OOB`) bayrağı varsayılan stratejilerden çıkarılmıştır; yalnızca kullanıcı açıkça *Güçlü* modu seçerse ve yerel PC trafiğinde kullanılır.

## 2. 2 Aşamalı GitHub Actions & SignPath Foundation Akışı (`@v3`)

`.github/workflows/build-release.yml` commit SHA'ya sabitlenmiş Action'larla ve `persist-credentials: false` ilkesiyle üç ayrık işte çalışır:

1. **`build` işi (`permissions: contents: read`):**
   - `cargo test --locked --workspace`, UI testleri (`node --test`) ve yol anonimleştirmeli `cargo build --locked --release --workspace` (`+crt-static`, `--remap-path-prefix`) çalıştırır.
   - `Test-PeNoVcRuntime` ile ikililerde `VCRUNTIME140` bağımlılığı olmadığını doğrular.
   - Salt okunur `--list-adapters`, `--version` ve ephemeral `--self-test` doğrulamalarını yapar.
   - İmzalanmamış `sieve-service.exe` ve `sieve-ui.exe` dosyalarını `sieve-unsigned-bins` artifact'ı olarak yükler ve `bins_artifact_id` çıktısını aktarır.
2. **`package` işi (`needs: build`, `permissions: contents: read`):**
   - **Aşama 1:** `SIGNPATH_API_TOKEN` tanımlıysa `sieve-unsigned-bins` artifact'ını commit SHA'ya sabitlenmiş `signpath/github-action-submit-signing-request` (`v3`) ile `github-artifact-id` üzerinden imzalatır ve **imzalı** EXE'leri `dist/v1/` altına koyar.
   - İmzalı `sieve-service.exe` ve `sieve-ui.exe` ile Inno Setup 6 (`ISCC.exe /DMyAppVersion=v1 /DBuildNumber=<BUILD_NUMBER> installer\Sieve.iss`) kullanarak `SieveSetup-<surum>-x64.exe` paketini üretir.
   - **Aşama 2:** Setup dosyasını `sieve-unsigned-setup` olarak yükleyip SignPath ile ayrıca imzalatır.
   - `SHA256SUMS.txt` özetini üretir ve nihai artifact'ı yükler.
3. **`release` işi (`needs: [build, package]`, `permissions: contents: write`, yalnızca `v*` tag push):**
   - Nihai artifact'ı indirir ve `softprops/action-gh-release` (`v2`) ile taslak (`draft: true`) GitHub Release oluşturur.

## 3. SignPath Foundation Başvuru Adımları (%100 Ücretsiz)

1. Projeyi GitHub'da **herkese açık (public)** bir depoya yükle ve `LICENSE` (MIT) + `README.md` + `NASIL-CALISIR.md` dosyalarının güncel olduğundan emin ol.
2. GitHub Actions ile ilk `v1-b4` sürümünü (Release) oluştur (etiket `BUILD_NUMBER` ile eşleşmelidir: `v1-b<BUILD_NUMBER>`).
3. [https://signpath.org/](https://signpath.org/) adresinden açık kaynak kod imzalama başvurusunu doldur:
   - Depo URL'si, lisans (MIT), proje açıklaması (sürücüsüz yerel DNS/SNI geçidi, anti-cheat dostu, telemetri yok).
   - Derlemenin tamamen şeffaf şekilde GitHub Actions (`build-release.yml`) üzerinden üretildiğini belirt.
4. Onay sonrası SignPath panelinden proje slug ve signing policy slug bilgilerini al. *(İki farklı artifact tanımı kullanırsan `artifact-configuration-slug` alanını `build-release.yml` içine ekleyebilirsin.)*
5. GitHub deposunda **Settings → Secrets and variables → Actions** altına şu 4 gizli değişkeni ekle:
   - `SIGNPATH_API_TOKEN`
   - `SIGNPATH_ORGANIZATION_ID`
   - `SIGNPATH_PROJECT_SLUG`
   - `SIGNPATH_SIGNING_POLICY_SLUG`
6. Sonraki `v*` tag push'larında 2 aşamalı imzalama otomatik çalışacaktır.

## 4. Her Sürümde Proaktif Antivirüs Bildirim Kontrol Listesi

Sürümden sonra aşağıdaki resmi portallardan imzalı `SieveSetup-v1-b<BUILD_NUMBER>-x64.exe` dosyasını kontrol edip gerekirse yanlış alarm (false positive) kaydı aç:

0. **Otomatik güncelleme bildirimi:** SignPath imzalı `SieveSetup-v1-b<BUILD_NUMBER>-x64.exe` dosyasını `dist/` içine aldıktan sonra yerelde `cargo run --locked -p sieve-ui --example sign_update -- sign` çalıştırarak Ed25519 imzalı `dist/sieve-update.json` dosyasını üret ve taslak GitHub Release'e ekleyip yayımla.

1. **Bitdefender False Positive Formu:** `https://www.bitdefender.com/consumer/support/answer/29358/`
   - Kısa açıklama: *"Open-source MIT-licensed local DNS/SNI proxy utility for Windows. Zero kernel drivers, zero shell spawning, signed via SignPath Foundation."*
2. **Microsoft Defender Security Intelligence (WDSI):** `https://www.microsoft.com/en-us/wdsi/filesubmission`
3. **VirusTotal kontrolü:** Yayın notlarına `SHA256SUMS.txt` özetlerini ekle ki kullanıcılar bütünlüğü doğrulayabilsin.
