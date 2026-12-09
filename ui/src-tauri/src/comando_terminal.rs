//! O comando `cba` no terminal (#493).
//!
//! - **Windows:** o instalador (NSIS, `windows/hooks.nsh`) e o `install.ps1` põem
//!   a pasta do app no PATH do usuário. Aqui só se confere.
//! - **macOS e Linux:** o comando é `~/.local/bin/cba`. O `install.sh` cria o
//!   link; quem instalou pelo DMG usa "Instalar o comando cba no terminal" nas
//!   Configurações ([`instalar`]), que faz o mesmo: o link para o executável do
//!   app e, se `~/.local/bin` não estiver no PATH, um bloco marcado no perfil do
//!   shell (o mesmo texto do `install.sh`, que reconhece um o do outro).
//!
//! Nada aqui precisa de administrador.

use std::path::{Path, PathBuf};

use serde::Serialize;

/// Primeira linha do bloco que põe `~/.local/bin` no PATH (a mesma do
/// `install.sh`).
pub const MARCA: &str = "# cba: comando do Ctower Business Agents";

/// O comando `cba` no terminal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SituacaoComando {
    /// O app sabe instalar o comando neste sistema (macOS e Linux).
    pub disponivel: bool,
    /// O comando aponta para este executável.
    pub instalado: bool,
    /// Onde fica o comando (`~/.local/bin/cba`, ou o executável no Windows).
    pub caminho: Option<PathBuf>,
    /// A pasta do comando está no PATH de um terminal novo (pelo PATH atual ou
    /// pelo perfil do shell).
    pub no_path: bool,
    /// Perfil do shell alterado por [`instalar`] agora.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub perfil_alterado: Option<PathBuf>,
}

impl SituacaoComando {
    /// Uma linha para o texto do `cba admin app situacao`.
    pub fn resumo(&self) -> String {
        let onde = self
            .caminho
            .as_ref()
            .map(|c| c.display().to_string())
            .unwrap_or_default();
        match (self.instalado, self.no_path) {
            (true, true) => format!("instalado ({onde})"),
            (true, false) => format!("instalado em {onde}, mas a pasta não está no PATH"),
            (false, _) if self.disponivel => {
                "não instalado (Configurações › Instalar o comando cba no terminal)".into()
            }
            (false, _) => "não está no PATH (reinstale o app)".into(),
        }
    }
}

fn exe() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .map(|e| dunce::canonicalize(&e).unwrap_or(e))
}

fn path_atual() -> String {
    std::env::var("PATH").unwrap_or_default()
}

/// Situação do comando nesta máquina.
pub fn situacao() -> SituacaoComando {
    let exe = exe();
    if cfg!(windows) {
        let pasta = exe.as_deref().and_then(Path::parent);
        let no_path = pasta.is_some_and(|p| na_lista(&path_atual(), p));
        return SituacaoComando {
            disponivel: false,
            instalado: no_path,
            caminho: exe,
            no_path,
            perfil_alterado: None,
        };
    }
    match dirs::home_dir() {
        Some(home) => situacao_em(
            &home,
            exe.as_deref(),
            &path_atual(),
            cfg!(target_os = "macos"),
        ),
        None => SituacaoComando {
            disponivel: false,
            instalado: false,
            caminho: None,
            no_path: false,
            perfil_alterado: None,
        },
    }
}

/// Instala o comando (macOS e Linux).
pub fn instalar() -> Result<SituacaoComando, String> {
    if cfg!(windows) {
        return Err(
            "no Windows, o instalador do app põe o cba no PATH do usuário; reinstale o app se \
             o comando não aparecer num terminal novo"
                .into(),
        );
    }
    let home = dirs::home_dir().ok_or("pasta do usuário não encontrada")?;
    let exe = exe().ok_or("executável do app não encontrado")?;
    instalar_em(&home, &exe, &path_atual(), cfg!(target_os = "macos"))
}

fn sem_barra(p: &str) -> &str {
    p.trim_end_matches(['/', '\\'])
}

fn na_lista(path: &str, pasta: &Path) -> bool {
    let alvo = pasta.to_string_lossy();
    std::env::split_paths(path).any(|p| {
        let p = p.to_string_lossy();
        if cfg!(windows) {
            sem_barra(&p).eq_ignore_ascii_case(sem_barra(&alvo))
        } else {
            sem_barra(&p) == sem_barra(&alvo)
        }
    })
}

/// Perfis do shell que um terminal novo lê.
fn perfis(home: &Path, macos: bool) -> Vec<PathBuf> {
    let mut v = Vec::new();
    if macos {
        v.push(home.join(".zprofile"));
        let bash = home.join(".bash_profile");
        if bash.exists() {
            v.push(bash);
        }
    } else {
        v.push(home.join(".profile"));
    }
    v
}

fn perfil_cuida(perfil: &Path) -> bool {
    std::fs::read_to_string(perfil).is_ok_and(|t| t.contains(MARCA) || t.contains(".local/bin"))
}

fn situacao_em(home: &Path, exe: Option<&Path>, path: &str, macos: bool) -> SituacaoComando {
    let pasta = home.join(".local").join("bin");
    let caminho = pasta.join("cba");
    let instalado = match (dunce::canonicalize(&caminho), exe) {
        (Ok(alvo), Some(exe)) => alvo == dunce::canonicalize(exe).unwrap_or(exe.to_path_buf()),
        _ => false,
    };
    let no_path = na_lista(path, &pasta) || perfis(home, macos).iter().all(|p| perfil_cuida(p));
    SituacaoComando {
        disponivel: true,
        instalado,
        caminho: Some(caminho),
        no_path,
        perfil_alterado: None,
    }
}

fn instalar_em(
    home: &Path,
    exe: &Path,
    path: &str,
    macos: bool,
) -> Result<SituacaoComando, String> {
    let pasta = home.join(".local").join("bin");
    let caminho = pasta.join("cba");
    std::fs::create_dir_all(&pasta)
        .map_err(|e| format!("não foi possível criar {}: {e}", pasta.display()))?;
    let atual = situacao_em(home, Some(exe), path, macos);
    if !atual.instalado {
        match std::fs::symlink_metadata(&caminho) {
            Ok(m) if !m.file_type().is_symlink() => {
                return Err(format!(
                    "já existe um arquivo em {} que não é um link para o app; apague-o e tente \
                     de novo",
                    caminho.display()
                ));
            }
            Ok(_) => std::fs::remove_file(&caminho)
                .map_err(|e| format!("o link antigo em {} não saiu: {e}", caminho.display()))?,
            Err(_) => {}
        }
        criar_link(exe, &caminho)
            .map_err(|e| format!("o link em {} não foi criado: {e}", caminho.display()))?;
    }
    let mut perfil_alterado = None;
    if !na_lista(path, &pasta) {
        for perfil in perfis(home, macos) {
            if perfil_cuida(&perfil) {
                continue;
            }
            let mut texto = std::fs::read_to_string(&perfil).unwrap_or_default();
            if !texto.is_empty() && !texto.ends_with('\n') {
                texto.push('\n');
            }
            texto.push_str(&format!(
                "\n{MARCA} (app)\nexport PATH=\"$HOME/.local/bin:$PATH\"\n"
            ));
            std::fs::write(&perfil, texto)
                .map_err(|e| format!("{} não foi alterado: {e}", perfil.display()))?;
            perfil_alterado.get_or_insert(perfil);
        }
    }
    Ok(SituacaoComando {
        perfil_alterado,
        ..situacao_em(home, Some(exe), path, macos)
    })
}

#[cfg(unix)]
fn criar_link(alvo: &Path, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(alvo, link)
}

#[cfg(not(unix))]
fn criar_link(_: &Path, _: &Path) -> std::io::Result<()> {
    Err(std::io::Error::other("sem link neste sistema"))
}

#[tauri::command]
pub fn situacao_comando_terminal_app() -> SituacaoComando {
    situacao()
}

#[tauri::command]
pub async fn instalar_comando_terminal_app() -> Result<SituacaoComando, String> {
    tauri::async_runtime::spawn_blocking(instalar)
        .await
        .map_err(|e| format!("falha interna: {e}"))?
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn cenario() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        std::fs::create_dir_all(&home).unwrap();
        let exe = dir.path().join("App.app/Contents/MacOS/cba");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, "bin").unwrap();
        (dir, home, exe)
    }

    #[test]
    fn instala_o_link_e_o_bloco_do_perfil_uma_vez() {
        let (_d, home, exe) = cenario();
        let antes = situacao_em(&home, Some(&exe), "/usr/bin", true);
        assert!(!antes.instalado && !antes.no_path && antes.disponivel);
        let s = instalar_em(&home, &exe, "/usr/bin", true).unwrap();
        assert!(s.instalado && s.no_path, "{s:?}");
        assert_eq!(s.perfil_alterado, Some(home.join(".zprofile")));
        let link = home.join(".local/bin/cba");
        assert_eq!(std::fs::read_link(&link).unwrap(), exe);
        let s = instalar_em(&home, &exe, "/usr/bin", true).unwrap();
        assert_eq!(s.perfil_alterado, None);
        let perfil = std::fs::read_to_string(home.join(".zprofile")).unwrap();
        assert_eq!(perfil.matches(MARCA).count(), 1, "{perfil}");
    }

    #[test]
    fn com_a_pasta_no_path_nao_mexe_no_perfil_e_troca_link_antigo() {
        let (_d, home, exe) = cenario();
        let pasta = home.join(".local/bin");
        std::fs::create_dir_all(&pasta).unwrap();
        std::os::unix::fs::symlink(home.join("velho"), pasta.join("cba")).unwrap();
        let path = format!("/usr/bin:{}/", pasta.display());
        let s = instalar_em(&home, &exe, &path, false).unwrap();
        assert!(s.instalado && s.no_path);
        assert!(!home.join(".profile").exists());
        assert_eq!(std::fs::read_link(pasta.join("cba")).unwrap(), exe);
    }

    #[test]
    fn nao_apaga_um_arquivo_que_nao_e_link() {
        let (_d, home, exe) = cenario();
        let pasta = home.join(".local/bin");
        std::fs::create_dir_all(&pasta).unwrap();
        std::fs::write(pasta.join("cba"), "outro").unwrap();
        let e = instalar_em(&home, &exe, "/usr/bin", false).unwrap_err();
        assert!(e.contains("não é um link"), "{e}");
        assert_eq!(std::fs::read_to_string(pasta.join("cba")).unwrap(), "outro");
    }

    #[test]
    fn perfil_que_ja_cuida_do_path_conta() {
        let (_d, home, exe) = cenario();
        std::fs::write(home.join(".profile"), "PATH=\"$HOME/.local/bin:$PATH\"\n").unwrap();
        let s = instalar_em(&home, &exe, "/usr/bin", false).unwrap();
        assert!(s.no_path && s.perfil_alterado.is_none());
    }
}
