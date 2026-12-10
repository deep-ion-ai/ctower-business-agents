//! Convivência entre processos na configuração do app (#493): a trava das
//! alterações e o aviso às telas abertas.
//!
//! A configuração do app (as conexões, o cadastro dos projetos, o `app.json` e as
//! preferências) é alterada pela janela e pelo `cba admin`, às vezes ao mesmo
//! tempo. Toda alteração é ler, mudar e gravar sob a trava exclusiva
//! `<dados>/config/.trava` ([`travar`]), no padrão de `<dados>/sessoes/.trava`, e
//! a gravação é atômica. Sem a trava, duas gravações juntas leem a mesma versão e
//! a segunda apaga a mudança da primeira.
//!
//! A trava é reentrante na mesma thread: uma função que já a tem pode chamar outra
//! que também a pede (a trava de arquivo do sistema não é, e a segunda abertura
//! esperaria pela primeira para sempre).
//!
//! Depois de gravar, quem alterou avisa as telas pelo diário de eventos do app,
//! `<dados>/eventos/_app.jsonl` ([`notificar`]), com a [`Mudanca`] do que mudou.
//! As telas de Configurações acompanham esse diário como acompanham o de um
//! projeto. O diário do app não vai para o histórico de atividade, que é dos
//! projetos.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::marker::PhantomData;
use std::path::PathBuf;

use crate::dados::DiretorioDados;
use crate::eventos::{DiarioEventos, Evento, Mudanca, Notificador};

/// Arquivo da trava, na pasta da configuração.
const TRAVA: &str = ".trava";

/// "Projeto" do diário de eventos do app. Um slug de projeto nunca começa com
/// `_` (`cba_index::slug`), então não há colisão.
pub const DIARIO_DO_APP: &str = "_app";

thread_local! {
    /// Travas que a thread tem abertas, por arquivo, e quantas vezes (a
    /// reentrância).
    static ABERTAS: RefCell<HashMap<PathBuf, u32>> = RefCell::new(HashMap::new());
}

/// A trava da configuração. Liberada ao sair de escopo (a última da thread
/// fecha o arquivo).
#[derive(Debug)]
pub struct TravaConfig {
    caminho: PathBuf,
    _arquivo: Option<File>,
    /// A contagem é da thread: a trava não pode mudar de thread.
    _nao_send: PhantomData<*const ()>,
}

impl Drop for TravaConfig {
    fn drop(&mut self) {
        ABERTAS.with(|a| {
            let mut a = a.borrow_mut();
            if let Some(n) = a.get_mut(&self.caminho) {
                *n -= 1;
                if *n == 0 {
                    a.remove(&self.caminho);
                }
            }
        });
    }
}

/// Trava exclusiva da configuração do app, entre processos. Espera enquanto
/// outro processo (ou outra thread) a tiver.
pub fn travar(dados: &DiretorioDados) -> io::Result<TravaConfig> {
    let pasta = dados.config();
    let caminho = pasta.join(TRAVA);
    let ja_tem = ABERTAS.with(|a| a.borrow_mut().get_mut(&caminho).map(|n| *n += 1).is_some());
    if ja_tem {
        return Ok(TravaConfig {
            caminho,
            _arquivo: None,
            _nao_send: PhantomData,
        });
    }
    fs::create_dir_all(&pasta)?;
    let arquivo = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&caminho)?;
    arquivo.lock()?;
    ABERTAS.with(|a| a.borrow_mut().insert(caminho.clone(), 1));
    Ok(TravaConfig {
        caminho,
        _arquivo: Some(arquivo),
        _nao_send: PhantomData,
    })
}

/// Avisa as telas abertas que a configuração mudou. Falha ao avisar não desfaz a
/// gravação: vai só para o log, e a tela vê a mudança ao reler.
pub fn notificar(dados: &DiretorioDados, mudanca: Mudanca) {
    let evento = Evento {
        quando_ms: crate::tempo::agora_ms(),
        projeto: DIARIO_DO_APP.into(),
        analise: String::new(),
        mudanca,
        versao: 0,
        processo: std::process::id(),
        estado: None,
    };
    if let Err(e) = DiarioEventos::em(dados.eventos()).notificar(&evento) {
        tracing::warn!(erro = %e.kind(), "aviso de mudança da configuração não gravado");
    }
}

/// Faz `f` sob a trava e, se der certo, avisa as telas com `mudanca`.
pub fn alterar<T, E>(
    dados: &DiretorioDados,
    mudanca: Mudanca,
    f: impl FnOnce() -> Result<T, E>,
) -> Result<T, E>
where
    E: From<io::Error>,
{
    let trava = travar(dados)?;
    let r = f();
    drop(trava);
    if r.is_ok() {
        notificar(dados, mudanca);
    }
    r
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Barrier};
    use std::time::Duration;

    use super::*;

    #[test]
    fn trava_e_reentrante_na_mesma_thread() {
        let dir = tempfile::tempdir().unwrap();
        let dados = DiretorioDados::em(dir.path());
        let a = travar(&dados).unwrap();
        // Sem a reentrância, esta segunda trava esperaria pela primeira.
        let b = travar(&dados).unwrap();
        drop(b);
        drop(a);
        assert!(ABERTAS.with(|a| a.borrow().is_empty()));
        drop(travar(&dados).unwrap());
    }

    #[test]
    fn outra_thread_espera_a_trava() {
        let dir = tempfile::tempdir().unwrap();
        let dados = DiretorioDados::em(dir.path());
        let arquivo = dir.path().join("contador");
        fs::write(&arquivo, "0").unwrap();
        let largada = Arc::new(Barrier::new(8));
        let threads: Vec<_> = (0..8)
            .map(|_| {
                let (dados, arquivo, largada) = (dados.clone(), arquivo.clone(), largada.clone());
                std::thread::spawn(move || {
                    largada.wait();
                    for _ in 0..10 {
                        let _t = travar(&dados).unwrap();
                        let n: u32 = fs::read_to_string(&arquivo).unwrap().parse().unwrap();
                        std::thread::sleep(Duration::from_micros(200));
                        fs::write(&arquivo, (n + 1).to_string()).unwrap();
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        assert_eq!(fs::read_to_string(&arquivo).unwrap(), "80");
    }

    #[test]
    fn alterar_avisa_so_quando_da_certo() {
        let dir = tempfile::tempdir().unwrap();
        let dados = DiretorioDados::em(dir.path());
        let diario = DiarioEventos::em(dados.eventos());
        let falhou: Result<(), io::Error> =
            alterar(&dados, Mudanca::Conexoes, || Err(io::Error::other("x")));
        assert!(falhou.is_err());
        assert!(diario.ler(DIARIO_DO_APP).unwrap().is_empty());
        alterar::<_, io::Error>(&dados, Mudanca::Conexoes, || Ok(())).unwrap();
        let eventos = diario.ler(DIARIO_DO_APP).unwrap();
        assert_eq!(eventos.len(), 1);
        assert_eq!(eventos[0].mudanca, Mudanca::Conexoes);
        assert_eq!(eventos[0].projeto, DIARIO_DO_APP);
        // O histórico de atividade é dos projetos.
        assert!(!dados.historico().exists());
    }
}
