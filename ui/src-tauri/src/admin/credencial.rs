//! Leitura de segredos do `cba admin` (#493).
//!
//! O valor nunca vai como argumento (fica no histórico do shell e na lista de
//! processos). Ele entra por uma de duas opções:
//!
//! - `--credencial-stdin`: uma linha da entrada padrão. Num terminal, sem eco.
//!   Para scripts e agentes: `printf '%s\n' "$TOKEN" | cba admin … --credencial-stdin`.
//! - `--credencial-env NOME`: o valor da variável de ambiente `NOME`.
//!
//! O valor lido entra no mascaramento central (#436,
//! [`cba_repos::providers::mascara`]) antes de qualquer outra coisa, então nem a
//! saída, nem o log, nem uma mensagem de erro o mostram. As mensagens daqui citam
//! só a fonte (o nome da variável), nunca o valor.

use std::io::{self, BufRead, IsTerminal, Write};

use cba_repos::Secret;
use cba_repos::providers::mascara;

use super::saida::ErroAdmin;

/// De onde vem a credencial.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fonte {
    Stdin,
    /// Nome da variável de ambiente.
    Ambiente(String),
}

/// Lê a credencial da fonte e a registra no mascaramento central.
pub fn ler(fonte: &Fonte) -> Result<Secret, ErroAdmin> {
    ler_de(fonte, ler_linha_do_stdin, |n| std::env::var(n).ok())
}

/// [`ler`] com a entrada e o ambiente injetados (testes).
pub(crate) fn ler_de(
    fonte: &Fonte,
    linha: impl FnOnce() -> io::Result<String>,
    ambiente: impl Fn(&str) -> Option<String>,
) -> Result<Secret, ErroAdmin> {
    let valor = match fonte {
        Fonte::Stdin => {
            let lida = linha().map_err(|e| {
                ErroAdmin::falha_externa(format!(
                    "a credencial não pôde ser lida da entrada padrão: {}",
                    e.kind()
                ))
            })?;
            let valor = lida.trim_end_matches(['\r', '\n']).to_string();
            if valor.trim().is_empty() {
                return Err(ErroAdmin::validacao(
                    "a credencial lida da entrada padrão está vazia",
                ));
            }
            valor
        }
        Fonte::Ambiente(nome) => {
            if nome.is_empty() || !nome.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return Err(ErroAdmin::uso(format!(
                    "--credencial-env espera o nome de uma variável de ambiente (letras, \
                     números e _), não \"{}\"",
                    mascara::mascarar(nome)
                )));
            }
            match ambiente(nome) {
                Some(v) if !v.trim().is_empty() => v,
                Some(_) => {
                    return Err(ErroAdmin::validacao(format!(
                        "a variável de ambiente {nome} está vazia"
                    )));
                }
                None => {
                    return Err(ErroAdmin::validacao(format!(
                        "a variável de ambiente {nome} não está definida"
                    )));
                }
            }
        }
    };
    let segredo = Secret::new(valor);
    // Antes de qualquer uso: daqui em diante, nenhuma saída o mostra.
    mascara::registrar(&segredo);
    Ok(segredo)
}

/// Uma linha da entrada padrão. Num terminal, avisa no stderr e desliga o eco
/// enquanto lê.
fn ler_linha_do_stdin() -> io::Result<String> {
    let stdin = io::stdin();
    let terminal = stdin.is_terminal();
    if terminal {
        let mut e = io::stderr();
        let _ = write!(e, "Credencial (o que for digitado não aparece): ");
        let _ = e.flush();
    }
    let _eco = terminal.then(SemEco::desligar);
    let mut linha = String::new();
    stdin.lock().read_line(&mut linha)?;
    if terminal {
        eprintln!();
    }
    Ok(linha)
}

/// Eco do terminal desligado enquanto existir.
struct SemEco {
    #[cfg(unix)]
    anterior: Option<libc::termios>,
    #[cfg(windows)]
    anterior: Option<u32>,
}

#[cfg(unix)]
impl SemEco {
    fn desligar() -> Self {
        // SAFETY: `termios` é um struct C simples; tcgetattr o preenche e só o
        // usamos se a chamada der certo.
        unsafe {
            let mut t: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(libc::STDIN_FILENO, &mut t) != 0 {
                return Self { anterior: None };
            }
            let anterior = t;
            t.c_lflag &= !libc::ECHO;
            if libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &t) != 0 {
                return Self { anterior: None };
            }
            Self {
                anterior: Some(anterior),
            }
        }
    }
}

#[cfg(unix)]
impl Drop for SemEco {
    fn drop(&mut self) {
        if let Some(t) = &self.anterior {
            // SAFETY: devolve o estado lido em `desligar`.
            unsafe {
                libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, t);
            }
        }
    }
}

#[cfg(windows)]
impl SemEco {
    fn desligar() -> Self {
        use windows_sys::Win32::System::Console::{
            ENABLE_ECHO_INPUT, GetConsoleMode, GetStdHandle, STD_INPUT_HANDLE, SetConsoleMode,
        };
        // SAFETY: o modo é lido para uma variável local e só é trocado se a
        // leitura der certo.
        unsafe {
            let h = GetStdHandle(STD_INPUT_HANDLE);
            let mut modo = 0u32;
            if GetConsoleMode(h, &mut modo) == 0 {
                return Self { anterior: None };
            }
            if SetConsoleMode(h, modo & !ENABLE_ECHO_INPUT) == 0 {
                return Self { anterior: None };
            }
            Self {
                anterior: Some(modo),
            }
        }
    }
}

#[cfg(windows)]
impl Drop for SemEco {
    fn drop(&mut self) {
        use windows_sys::Win32::System::Console::{GetStdHandle, STD_INPUT_HANDLE, SetConsoleMode};
        if let Some(modo) = self.anterior {
            // SAFETY: devolve o modo lido em `desligar`.
            unsafe {
                SetConsoleMode(GetStdHandle(STD_INPUT_HANDLE), modo);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::admin::saida::Codigo;

    fn sem_ambiente(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn stdin_le_uma_linha_e_mascara() {
        let s = ler_de(
            &Fonte::Stdin,
            || Ok("tok-stdin-admin-123456\r\n".into()),
            sem_ambiente,
        )
        .unwrap();
        assert_eq!(s.expose(), "tok-stdin-admin-123456");
        assert_eq!(mascara::mascarar("a tok-stdin-admin-123456 b"), "a *** b");
        mascara::esquecer("tok-stdin-admin-123456");
    }

    #[test]
    fn stdin_vazio_e_erro_de_validacao() {
        let e = ler_de(&Fonte::Stdin, || Ok("\n".into()), sem_ambiente).unwrap_err();
        assert_eq!(e.codigo, Codigo::Validacao);
    }

    #[test]
    fn ambiente_le_a_variavel_sem_citar_o_valor() {
        let amb = |n: &str| (n == "CBA_TOKEN_TESTE").then(|| "tok-env-admin-654321".to_string());
        let s = ler_de(
            &Fonte::Ambiente("CBA_TOKEN_TESTE".into()),
            || unreachable!(),
            amb,
        )
        .unwrap();
        assert_eq!(s.expose(), "tok-env-admin-654321");
        assert_eq!(mascara::mascarar("tok-env-admin-654321"), "***");
        mascara::esquecer("tok-env-admin-654321");

        let e = ler_de(
            &Fonte::Ambiente("CBA_NAO_HA".into()),
            || unreachable!(),
            amb,
        )
        .unwrap_err();
        assert_eq!(e.codigo, Codigo::Validacao);
        assert_eq!(
            e.mensagem,
            "a variável de ambiente CBA_NAO_HA não está definida"
        );
        let e = ler_de(
            &Fonte::Ambiente("tok com espaço".into()),
            || unreachable!(),
            amb,
        )
        .unwrap_err();
        assert_eq!(e.codigo, Codigo::Uso);
    }
}
