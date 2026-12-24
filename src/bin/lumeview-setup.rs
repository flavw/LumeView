#![cfg_attr(windows, windows_subsystem = "windows")]

#[derive(Default)]
struct Options {
    silent: bool,
    stage_only: bool,
    close_running: bool,
    target: Option<String>,
    language: usize,
}
impl Options {
    fn parse(args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut options = Self::default();
        for arg in args {
            match arg.to_ascii_lowercase().as_str() {
                "/s" | "/silent" | "--silent" => options.silent = true,
                "--stage-only" => options.stage_only = true,
                "--close-running" => options.close_running = true,
                _ if arg.starts_with("--target=") => {
                    let target = arg[9..].to_owned();
                    if target.is_empty() {
                        return Err("Empty target directory.".into());
                    }
                    options.target = Some(target);
                }
                _ if arg.starts_with("--lang=") => {
                    options.language = match arg[7..].to_ascii_lowercase().as_str() {
                        "en" => 0,
                        "pt" => 1,
                        "es" => 2,
                        "fr" => 3,
                        "de" => 4,
                        "ja" => 5,
                        "it" => 6,
                        "zh" => 7,
                        "ru" => 8,
                        "ko" => 9,
                        "pl" => 10,
                        "tr" => 11,
                        "uk" => 12,
                        "nl" => 13,
                        "zh-tw" => 14,
                        _ => return Err("Supported languages: en, pt, es, fr, de, ja, it, zh, zh-tw, ru, ko, pl, tr, uk, nl.".into()),
                    };
                }
                _ => return Err(format!("Unknown argument: {arg}")),
            }
        }
        if options.stage_only && options.target.is_none() {
            return Err("--stage-only requires --target=<directory>.".into());
        }
        Ok(options)
    }
}

#[cfg(windows)]
mod installer {
    use super::Options;
    use std::{
        hash::{Hash, Hasher},
        os::windows::process::CommandExt,
        process::Command,
    };
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0},
        System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject},
        UI::WindowsAndMessaging::{MessageBoxW, IDYES, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONWARNING, MB_YESNO},
    };
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }
    fn message(text: &str, flags: u32) -> i32 {
        unsafe {
            MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide("LumeView Setup").as_ptr(), flags)
        }
    }
    struct Lock(HANDLE);
    impl Drop for Lock {
        fn drop(&mut self) {
            unsafe {
                ReleaseMutex(self.0);
                CloseHandle(self.0);
            }
        }
    }
    impl Lock {
        fn acquire() -> Result<Self, (i32, String)> {
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            std::env::var_os("LOCALAPPDATA").hash(&mut hash);
            let name = wide(&format!("Local\\LumeViewSetup-{:016x}", hash.finish()));
            let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
            if handle.is_null() {
                return Err((1603, std::io::Error::last_os_error().to_string()));
            }
            let result = unsafe { WaitForSingleObject(handle, 0) };
            if result == WAIT_OBJECT_0 || result == WAIT_ABANDONED {
                return Ok(Self(handle));
            }
            unsafe {
                CloseHandle(handle);
            }
            Err((1618, "Another LumeView installation is in progress.".into()))
        }
    }
    fn io_error(e: std::io::Error) -> (i32, String) {
        let code = if matches!(e.raw_os_error(), Some(112 | 39)) { 112 } else { 1603 };
        (code, e.to_string())
    }
    fn install(options: &Options) -> Result<(), (i32, String)> {
        let _lock = Lock::acquire()?;
        let temp = tempfile::Builder::new().prefix("lumeview-setup-").tempdir().map_err(io_error)?;
        let zip = temp.path().join("payload.zip");
        let script = temp.path().join("install.ps1");
        std::fs::write(&zip, include_bytes!(env!("LUMEVIEW_INSTALLER_PAYLOAD"))).map_err(io_error)?;
        std::fs::write(&script, include_bytes!("../../installer/install.ps1")).map_err(io_error)?;
        let mut command = Command::new("powershell.exe");
        command
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(script)
            .arg("-Payload")
            .arg(zip)
            .creation_flags(0x08000000);
        if let Some(target) = &options.target {
            command.arg("-Target").arg(target);
        }
        if options.stage_only {
            command.arg("-StageOnly");
        }
        if options.close_running {
            command.arg("-CloseRunning");
        }
        let output = command.output().map_err(io_error)?;
        if !output.status.success() {
            return Err((
                output.status.code().unwrap_or(1603),
                String::from_utf8_lossy(&output.stderr).chars().take(1800).collect(),
            ));
        }
        Ok(())
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn concurrent_installation_and_disk_errors() {
            let lock = Lock::acquire().unwrap_or_else(|e| panic!("{}", e.1));
            let code = std::thread::spawn(|| match Lock::acquire() {
                Ok(_) => 0,
                Err((code, _)) => code,
            })
            .join()
            .unwrap();
            assert_eq!(code, 1618);
            drop(lock);
            assert_eq!(io_error(std::io::Error::from_raw_os_error(112)).0, 112);
            assert_eq!(io_error(std::io::Error::from_raw_os_error(39)).0, 112);
            assert_eq!(io_error(std::io::Error::from_raw_os_error(5)).0, 1603);
        }
    }
    pub fn run() -> i32 {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let silent_requested =
            args.iter().any(|a| matches!(a.to_ascii_lowercase().as_str(), "/s" | "/silent" | "--silent"));
        let options = match Options::parse(args.into_iter()) {
            Ok(options) => options,
            Err(error) => {
                if !silent_requested {
                    message(&error, MB_ICONERROR);
                }
                return 87;
            }
        };
        let prompts = [
            "Install LumeView for this user?\n\nCreates a shortcut and registers Open with. Your default apps will not be changed.",
            "Instalar o LumeView para este usuário?\n\nCria um atalho e registra Abrir com. Seus aplicativos padrão não serão alterados.",
            "¿Instalar LumeView para este usuario?\n\nCrea un acceso directo y registra Abrir con. No cambia las aplicaciones predeterminadas.",
            "Installer LumeView pour cet utilisateur ?\n\nCrée un raccourci et ajoute Ouvrir avec. Les applications par défaut restent inchangées.",
            "LumeView für dieses Benutzerkonto installieren?\n\nErstellt eine Verknüpfung und fügt LumeView zu „Öffnen mit“ hinzu. Die Standard-Apps bleiben unverändert.",
            "このユーザーにLumeViewをインストールしますか？\n\nショートカットを作成し、LumeViewを「プログラムから開く」に追加します。既定のアプリは変更されません。",
            "Installare LumeView per questo utente?\n\nCrea un collegamento e aggiunge LumeView ad Apri con. Le app predefinite non vengono modificate.",
            "要为当前用户安装 LumeView 吗？\n\n这将创建快捷方式并将 LumeView 添加到“打开方式”，不会更改您的默认应用。",
            "Установить LumeView для этого пользователя?\n\nБудет создан ярлык и добавлен пункт «Открыть с помощью». Приложения по умолчанию не изменятся.",
            "현재 사용자에게 LumeView를 설치하시겠습니까?\n\n바로 가기를 만들고 연결 프로그램에 추가합니다. 기본 앱은 변경되지 않습니다.",
            "Zainstalować LumeView dla tego użytkownika?\n\nUtworzy skrót i doda pozycję Otwórz za pomocą. Domyślne aplikacje nie zostaną zmienione.",
            "LumeView bu kullanıcı için kurulsun mu?\n\nKısayol oluşturur ve Birlikte aç menüsüne ekler. Varsayılan uygulamalarınız değiştirilmez.",
            "Встановити LumeView для цього користувача?\n\nБуде створено ярлик і додано пункт «Відкрити за допомогою». Типові програми не зміняться.",
            "LumeView voor deze gebruiker installeren?\n\nMaakt een snelkoppeling en voegt Openen met toe. Uw standaardapps worden niet gewijzigd.",
            "要為目前使用者安裝 LumeView 嗎？\n\n這將建立捷徑並將 LumeView 新增至「開啟檔案」，不會變更您的預設應用程式。",
        ];
        if !options.silent && message(prompts[options.language], MB_YESNO | MB_ICONINFORMATION) != IDYES {
            return 1602;
        }
        let mut result = install(&options);
        if !options.silent && !options.close_running && matches!(&result, Err((1001, _))) {
            let close_prompts = [
                "LumeView is currently running.\n\nClose it and continue installing?",
                "O LumeView está aberto no momento.\n\nDeseja fechá-lo e continuar a instalação?",
                "LumeView está abierto en este momento.\n\n¿Cerrarlo y continuar con la instalación?",
                "LumeView est actuellement ouvert.\n\nLe fermer et poursuivre l’installation ?",
                "LumeView wird derzeit ausgeführt.\n\nSchließen und mit der Installation fortfahren?",
                "LumeViewは現在実行中です。\n\n終了してインストールを続行しますか？",
                "LumeView è attualmente in esecuzione.\n\nChiuderlo e continuare l’installazione?",
                "LumeView 当前正在运行。\n\n是否关闭它并继续安装？",
                "LumeView сейчас запущен.\n\nЗакрыть его и продолжить установку?",
                "LumeView가 현재 실행 중입니다.\n\n종료하고 설치를 계속하시겠습니까?",
                "LumeView jest obecnie uruchomiony.\n\nZamknąć go i kontynuować instalację?",
                "LumeView şu anda çalışıyor.\n\nKapatılıp kuruluma devam edilsin mi?",
                "LumeView зараз запущено.\n\nЗакрити його та продовжити встановлення?",
                "LumeView is momenteel geopend.\n\nSluiten en doorgaan met installeren?",
                "LumeView 目前正在執行。\n\n要關閉它並繼續安裝嗎？",
            ];
            if message(close_prompts[options.language], MB_YESNO | MB_ICONWARNING) == IDYES {
                let retry = Options {
                    silent: options.silent,
                    stage_only: options.stage_only,
                    close_running: true,
                    target: options.target.clone(),
                    language: options.language,
                };
                result = install(&retry);
            } else {
                return 1602;
            }
        }
        match result {
            Ok(()) => {
                if !options.silent {
                    let completed = [
                        "LumeView installed successfully.",
                        "LumeView instalado com sucesso.",
                        "LumeView instalado correctamente.",
                        "LumeView installé avec succès.",
                        "LumeView wurde erfolgreich installiert.",
                        "LumeViewをインストールしました。",
                        "LumeView è stato installato.",
                        "LumeView 安装成功。",
                        "LumeView успешно установлен.",
                        "LumeView가 성공적으로 설치되었습니다.",
                        "LumeView został pomyślnie zainstalowany.",
                        "LumeView başarıyla kuruldu.",
                        "LumeView успішно встановлено.",
                        "LumeView is succesvol geïnstalleerd.",
                        "LumeView 安裝成功。",
                    ];
                    message(completed[options.language], MB_ICONINFORMATION);
                }
                0
            }
            Err((code, error)) => {
                if !options.silent {
                    let failed = [
                        "Installation failed",
                        "Falha na instalação",
                        "Error de instalación",
                        "Échec de l’installation",
                        "Installation fehlgeschlagen",
                        "インストールに失敗しました",
                        "Installazione non riuscita",
                        "安装失败",
                        "Ошибка установки",
                        "설치 실패",
                        "Instalacja nie powiodła się",
                        "Kurulum başarısız",
                        "Помилка встановлення",
                        "Installatie mislukt",
                        "安裝失敗",
                    ];
                    message(&format!("{} ({code}):\n{error}", failed[options.language]), MB_ICONERROR);
                }
                code
            }
        }
    }
}
#[cfg(windows)]
fn main() {
    std::process::exit(installer::run());
}
#[cfg(not(windows))]
fn main() {
    eprintln!("This installer is for Windows only.");
    std::process::exit(1633);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn silent_flags_and_language_are_validated() {
        for flag in ["/S", "/silent", "--silent"] {
            let options = Options::parse([flag.into(), "--lang=fr".into()].into_iter()).unwrap();
            assert!(options.silent);
            assert_eq!(options.language, 3);
        }
        assert!(Options::parse(["--lang=xx".into()].into_iter()).is_err());
        assert_eq!(Options::parse(["--lang=de".into()].into_iter()).unwrap().language, 4);
        assert_eq!(Options::parse(["--lang=ja".into()].into_iter()).unwrap().language, 5);
        assert_eq!(Options::parse(["--lang=it".into()].into_iter()).unwrap().language, 6);
        assert_eq!(Options::parse(["--lang=zh".into()].into_iter()).unwrap().language, 7);
        assert_eq!(Options::parse(["--lang=ru".into()].into_iter()).unwrap().language, 8);
        assert_eq!(Options::parse(["--lang=ko".into()].into_iter()).unwrap().language, 9);
        assert_eq!(Options::parse(["--lang=pl".into()].into_iter()).unwrap().language, 10);
        assert_eq!(Options::parse(["--lang=tr".into()].into_iter()).unwrap().language, 11);
        assert_eq!(Options::parse(["--lang=uk".into()].into_iter()).unwrap().language, 12);
        assert_eq!(Options::parse(["--lang=nl".into()].into_iter()).unwrap().language, 13);
        assert_eq!(Options::parse(["--lang=zh-TW".into()].into_iter()).unwrap().language, 14);
        assert!(Options::parse(["--stage-only".into()].into_iter()).is_err());
        assert!(Options::parse(["/invalid".into()].into_iter()).is_err());
        let options =
            Options::parse(["--stage-only".into(), "--target=C:\\test folder".into()].into_iter()).unwrap();
        assert!(options.stage_only);
        assert_eq!(options.target.as_deref(), Some("C:\\test folder"));
    }
}
