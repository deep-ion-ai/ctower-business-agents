//! Atualização dos repositórios de código ao iniciar uma sessão do agente (#434).
//!
//! [`atualizar`] roda [`cba_repos::atualizacao::atualizar_para_sessao`] em todos
//! os repositórios de código do projeto, **em paralelo**, cada um com o seu
//! resultado. O token vem do chaveiro (ou do comando de credencial) e fica só no
//! ambiente do `git`, como no clone. [`sem_atualizar`] monta o resultado quando a
//! atualização não deve rodar (outra sessão ativa no mesmo código), com o commit
//! em uso. [`registro`] é o que fica na análise
//! ([`cba_core::codigo_da_sessao`]).
//!
//! Quem decide se atualiza (análise nova, preferência do projeto, outra sessão)
//! é o app.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::thread;
use std::time::Duration;

use cba_core::codigo_da_sessao::{CodigoDaSessao, CodigoUsado};
use cba_index::Projeto;
use cba_repos::RepositorioCodigo;
use cba_repos::atualizacao::{CodigoNaSessao, SituacaoCodigo, atualizar_para_sessao};
use cba_repos::chaveiro::token_do_repositorio;
use cba_repos::demanda::Ferramentas;

/// Os repositórios de código do projeto com a pasta local de cada um. Sem pasta
/// no cadastro (cadastro antigo, de uma forja só), vale a primeira pasta do
/// projeto.
pub fn clones(projeto: &Projeto) -> Vec<(&RepositorioCodigo, PathBuf)> {
    projeto
        .repositorios
        .codigo
        .iter()
        .filter_map(|r| {
            let pasta = r
                .pasta
                .clone()
                .or_else(|| projeto.pastas.first().map(|p| p.caminho.clone()))?;
            Some((r, pasta))
        })
        .collect()
}

/// Atualiza todos os repositórios de código do projeto, em paralelo. `prazo`
/// vale para a rede de cada um; `pular` é a marca do analista.
pub fn atualizar(
    projeto: &Projeto,
    f: &Ferramentas,
    prazo: Duration,
    pular: &AtomicBool,
) -> Vec<CodigoNaSessao> {
    let lista = clones(projeto);
    thread::scope(|s| {
        let tarefas: Vec<_> = lista
            .iter()
            .map(|(repo, pasta)| {
                s.spawn(move || {
                    let (token, aviso) = match token_do_repositorio(repo, f.chaveiro.as_ref()) {
                        Ok(t) => (t, None),
                        // Sem a credencial, tenta assim mesmo (SSH, repositório
                        // público); se falhar, o motivo vai junto.
                        Err(e) => (None, Some(format!("credencial de {}: {e}", repo.rotulo()))),
                    };
                    let mut r =
                        atualizar_para_sessao(&f.git, repo, pasta, token.as_ref(), prazo, pular);
                    if r.situacao == SituacaoCodigo::Falhou
                        && let Some(aviso) = aviso
                    {
                        r.detalhe = Some(match r.detalhe.take() {
                            Some(d) => format!("{aviso}; {d}"),
                            None => aviso,
                        });
                    }
                    r
                })
            })
            .collect();
        lista
            .iter()
            .zip(tarefas)
            .map(|((repo, pasta), t)| {
                t.join().unwrap_or_else(|_| {
                    CodigoNaSessao::sem_atualizar(&f.git, repo, pasta, SituacaoCodigo::Falhou)
                })
            })
            .collect()
    })
}

/// O resultado sem atualizar (`situacao`: outra sessão ativa, analista pulou),
/// com o commit em uso de cada repositório.
pub fn sem_atualizar(
    projeto: &Projeto,
    f: &Ferramentas,
    situacao: SituacaoCodigo,
) -> Vec<CodigoNaSessao> {
    clones(projeto)
        .into_iter()
        .map(|(repo, pasta)| CodigoNaSessao::sem_atualizar(&f.git, repo, &pasta, situacao))
        .collect()
}

/// Algum repositório mudou de commit.
pub fn mudou(resultados: &[CodigoNaSessao]) -> bool {
    resultados.iter().any(|r| r.situacao.atualizou())
}

/// O que fica na análise: por repositório, a situação, o commit usado e o
/// anterior (quando avançou). Sem pastas nem credenciais.
pub fn registro(resultados: &[CodigoNaSessao], instante_ms: u64) -> CodigoDaSessao {
    CodigoDaSessao {
        instante_ms,
        repositorios: resultados
            .iter()
            .map(|r| {
                let situacao = serde_json::to_value(r.situacao)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned))
                    .unwrap_or_default();
                let atualizado = r.situacao.atualizou();
                CodigoUsado {
                    repositorio: r.repositorio.clone(),
                    situacao,
                    atualizado,
                    commit: r.depois.as_ref().map(|c| c.sha.clone()),
                    anterior: atualizado
                        .then(|| r.antes.as_ref().map(|c| c.sha.clone()))
                        .flatten(),
                    mensagem: r.mensagem.clone(),
                }
            })
            .collect(),
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use cba_repos::ForgeKind;
    use std::path::Path;
    use std::process::Command;

    fn git(dir: &Path, args: &[&str]) -> String {
        let o = Command::new("git")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .args([
                "-c",
                "user.name=Teste",
                "-c",
                "user.email=teste@example.com",
                "-c",
                "init.defaultBranch=main",
            ])
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(
            o.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        String::from_utf8_lossy(&o.stdout).trim_end().to_string()
    }

    /// Remoto bare + clone; devolve o repositório cadastrado e o remoto.
    fn repositorio(raiz: &Path, nome: &str) -> (RepositorioCodigo, PathBuf) {
        let semente = raiz.join(format!("semente-{nome}"));
        std::fs::create_dir_all(&semente).unwrap();
        git(&semente, &["init", "-q"]);
        std::fs::write(semente.join("a.txt"), "a\n").unwrap();
        git(&semente, &["add", "-A"]);
        git(&semente, &["commit", "-q", "-m", "base"]);
        let remoto = raiz.join(format!("{nome}.git"));
        git(
            raiz,
            &[
                "clone",
                "-q",
                "--bare",
                semente.to_str().unwrap(),
                remoto.to_str().unwrap(),
            ],
        );
        let url = format!("file://{}", remoto.display());
        let clone = raiz.join(nome);
        git(raiz, &["clone", "-q", &url, clone.to_str().unwrap()]);
        (
            RepositorioCodigo {
                forja: ForgeKind::Github,
                host: "github.com".into(),
                caminho: format!("exemplo/{nome}"),
                url_clone: url,
                pasta: Some(clone),
                branch: "main".into(),
                ..Default::default()
            },
            remoto,
        )
    }

    fn avancar(raiz: &Path, remoto: &Path, nome: &str) {
        let outro = raiz.join(format!("outro-{nome}"));
        git(
            raiz,
            &[
                "clone",
                "-q",
                &format!("file://{}", remoto.display()),
                outro.to_str().unwrap(),
            ],
        );
        std::fs::write(outro.join("b.txt"), "b\n").unwrap();
        git(&outro, &["add", "-A"]);
        git(&outro, &["commit", "-q", "-m", "novo"]);
        git(&outro, &["push", "-q", "origin", "main"]);
    }

    #[test]
    fn varios_repositorios_cada_um_com_o_seu_resultado() {
        let tmp = tempfile::tempdir().unwrap();
        let raiz = dunce::canonicalize(tmp.path()).unwrap();
        let (api, remoto_api) = repositorio(&raiz, "api");
        let (web, _) = repositorio(&raiz, "web");
        avancar(&raiz, &remoto_api, "api");
        // O web fica sujo.
        std::fs::write(web.pasta.as_ref().unwrap().join("a.txt"), "mexido\n").unwrap();

        let mut projeto = Projeto::novo("Faturamento", [&raiz]).unwrap();
        projeto.repositorios.codigo = vec![api, web];
        let f = Ferramentas {
            git: "git".into(),
            ..Default::default()
        };
        let r = atualizar(
            &projeto,
            &f,
            Duration::from_secs(30),
            &AtomicBool::new(false),
        );
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].situacao, SituacaoCodigo::Atualizado, "{:?}", r[0]);
        assert_eq!(
            r[1].situacao,
            SituacaoCodigo::AlteracoesLocais,
            "{:?}",
            r[1]
        );
        assert!(mudou(&r));

        let reg = registro(&r, 7);
        assert_eq!(reg.repositorios[0].situacao, "atualizado");
        assert!(reg.repositorios[0].atualizado);
        assert!(reg.repositorios[0].anterior.is_some());
        assert_eq!(reg.repositorios[1].situacao, "alteracoes-locais");
        assert_eq!(reg.repositorios[1].anterior, None);
        let json = serde_json::to_string(&reg).unwrap();
        assert!(
            !json.contains(raiz.to_str().unwrap()),
            "sem pastas locais: {json}"
        );

        let r = sem_atualizar(&projeto, &f, SituacaoCodigo::OutraSessao);
        assert!(r.iter().all(|x| x.situacao == SituacaoCodigo::OutraSessao));
        assert!(!mudou(&r));
    }
}
