//! Leitura-alteração-gravação da configuração do app sob a trava, com o aviso às
//! telas (#493; detalhes em [`cba_core::configuracao`]). Os comandos Tauri e o
//! `cba admin` passam pelas mesmas funções, então os dois convivem sem perder
//! alteração.

use cba_core::configuracao;
use cba_core::dados::DiretorioDados;
use cba_core::eventos::Mudanca;

/// Faz `f` sob a trava da configuração e, se der certo, avisa as telas abertas
/// com `mudanca`.
pub fn alterar<T>(
    dados: &DiretorioDados,
    mudanca: Mudanca,
    f: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    let trava = configuracao::travar(dados)
        .map_err(|e| format!("a configuração do app está inacessível: {e}"))?;
    let r = f();
    drop(trava);
    if r.is_ok() {
        configuracao::notificar(dados, mudanca);
    }
    r
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::{Arc, Barrier, Mutex, mpsc};
    use std::time::{Duration, Instant};

    use cba_core::configuracao::DIARIO_DO_APP;
    use cba_repos::providers::{Conexao, FonteCredencial};

    use super::*;
    use crate::vigia::{Aviso, INTERVALO, Vigias};

    fn conexao(nome: &str) -> Conexao {
        Conexao {
            id: String::new(),
            nome: nome.into(),
            tipo: "github".into(),
            endereco: "https://github.com".into(),
            credencial: FonteCredencial::Chaveiro {
                conta: String::new(),
            },
            opcoes: BTreeMap::new(),
        }
    }

    /// O CLI e a janela gravando conexões ao mesmo tempo (duas threads, cada uma
    /// com a sua leitura-alteração-gravação): nenhuma conexão se perde.
    #[test]
    fn gravacoes_simultaneas_nao_perdem_alteracao() {
        let dir = tempfile::tempdir().unwrap();
        let dados = DiretorioDados::em(dir.path());
        let largada = Arc::new(Barrier::new(2));
        let threads: Vec<_> = ["cli", "janela"]
            .into_iter()
            .map(|quem| {
                let (dados, largada) = (dados.clone(), largada.clone());
                std::thread::spawn(move || {
                    largada.wait();
                    for i in 0..15 {
                        crate::conexoes::salvar(&dados, conexao(&format!("{quem} {i}"))).unwrap();
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        let lista = crate::conexoes::conexoes(&dados).unwrap();
        assert_eq!(lista.len(), 30);
    }

    /// Uma tela aberta (vigia do diário do app) recebe a alteração feita por
    /// outro processo em menos de 1 s.
    #[test]
    fn tela_aberta_ve_a_alteracao_em_menos_de_um_segundo() {
        let dir = tempfile::tempdir().unwrap();
        let dados = DiretorioDados::em(dir.path());
        let vigias = Vigias::em(dados.eventos(), INTERVALO);
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let _id = vigias.assinar(DIARIO_DO_APP, move |a| {
            let _ = tx.lock().unwrap().send((Instant::now(), a.clone()));
        });
        let antes = Instant::now();
        crate::conexoes::salvar(&dados, conexao("Forja da empresa")).unwrap();
        let (quando, aviso) = rx.recv_timeout(Duration::from_secs(1)).expect("aviso");
        assert!(quando - antes < Duration::from_secs(1));
        assert!(
            matches!(
                aviso,
                Aviso::Mudanca {
                    mudanca: Mudanca::Conexoes,
                    ..
                }
            ),
            "{aviso:?}"
        );
    }
}
