//! Clone inicial dos repositórios de código e tokens no chaveiro do sistema
//! (#179): pasta base dos clones, tokens globais por host e próprios de um
//! repositório, "Testar acesso" e o clone com progresso por repositório.
//!
//! O token chega da tela só para ser gravado no chaveiro ou usado no teste de
//! acesso; não volta para a tela, não vai para o cadastro nem para o log.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use cba_core::dados::DiretorioDados;
use cba_repos::acessos::testar_acesso_repositorio;
use cba_repos::chaveiro::{
    Chaveiro, conta_comando_global, conta_global, conta_propria, token_do_repositorio,
};
use cba_repos::clone::{Progresso, clonar, foi_cancelado};
use cba_repos::demanda::Ferramentas;
use cba_repos::{RepositorioCodigo, Secret};
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;

use crate::primeiro_uso::Preferencias;

/// Pasta base sugerida para os clones: `Documentos/ctower-business-repos`.
pub fn pasta_clones_sugerida() -> Option<PathBuf> {
    crate::primeiro_uso::base_sugerida()
        .and_then(|b| b.parent().map(|d| d.join("ctower-business-repos")))
}

/// Pasta base dos clones: a das preferências ou a sugerida.
pub fn pasta_clones(dados: &DiretorioDados) -> Result<Option<PathBuf>, String> {
    Ok(Preferencias::ler(dados)?
        .pasta_clones
        .or_else(pasta_clones_sugerida))
}

/// Grava a pasta base dos clones (caminho completo).
pub fn definir_pasta_clones(dados: &DiretorioDados, pasta: &str) -> Result<PathBuf, String> {
    crate::travado::alterar(dados, cba_core::eventos::Mudanca::Configuracao, || {
        let p = PathBuf::from(pasta.trim());
        if !p.is_absolute() {
            return Err(format!(
                "informe o caminho completo da pasta dos clones: {}",
                p.display()
            ));
        }
        let mut prefs = Preferencias::ler(dados)?;
        prefs.pasta_clones = Some(p.clone());
        prefs.gravar(dados)?;
        Ok(p)
    })
}

/// Onde vale um token: o host inteiro (`caminho` vazio) ou só um repositório.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlvoToken {
    pub host: String,
    #[serde(default)]
    pub caminho: Option<String>,
}

impl AlvoToken {
    pub(crate) fn conta(&self) -> Result<String, String> {
        let host = self.host.trim();
        if host.is_empty() || host.contains('/') || host.contains(':') {
            return Err(format!("host inválido: {:?}", self.host));
        }
        Ok(match self.caminho.as_deref().map(str::trim) {
            Some(c) if !c.is_empty() => conta_propria(&RepositorioCodigo {
                host: host.into(),
                caminho: c.into(),
                ..Default::default()
            }),
            _ => conta_global(host),
        })
    }
}

pub fn salvar_token(chaveiro: &dyn Chaveiro, alvo: &AlvoToken, token: &str) -> Result<(), String> {
    let token = token.trim();
    if token.is_empty() {
        return Err("informe o token".into());
    }
    let conta = alvo.conta()?;
    chaveiro.gravar(&conta, &Secret::new(token))?;
    // O token guardado substitui o comando do host (#193).
    if conta == conta_global(&alvo.host) {
        chaveiro.apagar(&conta_comando_global(&alvo.host))?;
    }
    Ok(())
}

pub fn apagar_token(chaveiro: &dyn Chaveiro, alvo: &AlvoToken) -> Result<(), String> {
    chaveiro.apagar(&alvo.conta()?)
}

/// Guarda o token do alvo (a tela e o `cba admin acesso token`): o último teste
/// deixa de valer e as telas abertas são avisadas.
pub fn guardar_token(
    dados: &DiretorioDados,
    chaveiro: &dyn Chaveiro,
    alvo: &AlvoToken,
    token: &str,
) -> Result<(), String> {
    salvar_token(chaveiro, alvo, token)?;
    crate::acessos::esquecer_teste(dados, &alvo.conta()?)?;
    crate::acessos::avisar_telas(dados);
    Ok(())
}

/// Apaga o token do alvo, com o mesmo esquecimento do teste e o aviso às telas.
pub fn remover_token(
    dados: &DiretorioDados,
    chaveiro: &dyn Chaveiro,
    alvo: &AlvoToken,
) -> Result<(), String> {
    apagar_token(chaveiro, alvo)?;
    crate::acessos::esquecer_teste(dados, &alvo.conta()?)?;
    crate::acessos::avisar_telas(dados);
    Ok(())
}

/// Para cada alvo, se há token guardado (nunca o token).
pub fn tokens_guardados(chaveiro: &dyn Chaveiro, alvos: &[AlvoToken]) -> Result<Vec<bool>, String> {
    alvos
        .iter()
        .map(|a| Ok(chaveiro.ler(&a.conta()?)?.is_some()))
        .collect()
}

/// Testa o acesso de leitura: o token na API da forja (#215) e a URL no git. Com
/// `token` (digitado e ainda não gravado), usa ele; senão, o do repositório
/// (próprio, global do host ou comando).
pub fn testar(
    f: &Ferramentas,
    repo: &RepositorioCodigo,
    token: Option<&str>,
) -> Result<(), String> {
    let token = match token.map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => Some(Secret::new(t)),
        None => token_do_repositorio(repo, f.chaveiro.as_ref()).map_err(|e| e.to_string())?,
    };
    testar_acesso_repositorio(f, repo, token.as_ref())
}

/// "Testar conexão" do Jira no cadastro: os passos da prontidão, com o token
/// digitado (ainda não gravado) ou o do chaveiro.
pub fn testar_jira(
    f: &Ferramentas,
    jira: &cba_repos::JiraConfig,
    token: Option<&str>,
) -> cba_repos::prontidao::Integracao {
    // Com conexão (#437), os passos e a credencial são os dela.
    if !jira.conexao.trim().is_empty() {
        return cba_repos::prontidao::prontidao_tracker(
            &cba_repos::TrackerConfig::Jira(jira.clone()),
            f,
        );
    }
    match token.map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => {
            let memoria = cba_repos::chaveiro::ChaveiroMemoria::default();
            let _ = memoria.gravar(&conta_global(&jira.host()), &Secret::new(t));
            let f = Ferramentas {
                chaveiro: std::sync::Arc::new(memoria),
                ..f.clone()
            };
            cba_repos::prontidao::prontidao_jira(jira, &f)
        }
        None => cba_repos::prontidao::prontidao_jira(jira, f),
    }
}

/// "Testar conexão" das demandas (GitHub, GitLab ou Jira), com o valor da tela
/// (ainda não salvo). Jira aceita o token digitado; GitHub e GitLab usam o token
/// global do host (ou o comando de credencial).
pub fn testar_demandas(
    f: &Ferramentas,
    tracker: &cba_repos::TrackerConfig,
    token: Option<&str>,
) -> cba_repos::prontidao::Integracao {
    match tracker {
        cba_repos::TrackerConfig::Jira(j) => testar_jira(f, j, token),
        t => cba_repos::prontidao::prontidao_tracker(t, f),
    }
}

/// Evento do clone para a tela, por repositório (`indice` na lista pedida).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "tipo")]
pub enum EventoClone {
    Inicio {
        indice: usize,
    },
    Progresso {
        indice: usize,
        etapa: String,
        percentual: Option<u8>,
    },
    Concluido {
        indice: usize,
        pasta: PathBuf,
    },
    Falhou {
        indice: usize,
        erro: String,
    },
    /// O analista cancelou: a pasta parcial foi apagada.
    Cancelado {
        indice: usize,
    },
}

/// Resultado de um repositório: a pasta do clone (o repositório com `pasta`
/// preenchida) ou o erro.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultadoClone {
    pub repositorio: RepositorioCodigo,
    pub erro: Option<String>,
    /// Interrompido pelo analista (não é uma falha do clone).
    pub cancelado: bool,
}

/// O clone em andamento, para o "Cancelar" da tela alcançá-lo.
#[derive(Default)]
pub struct CloneEmAndamento(Mutex<Option<Arc<AtomicBool>>>);

impl CloneEmAndamento {
    /// Registra um clone novo; recusa se já há um em andamento.
    fn iniciar(&self) -> Result<Arc<AtomicBool>, String> {
        let mut g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if g.is_some() {
            return Err("já há um clone em andamento".into());
        }
        let flag = Arc::new(AtomicBool::new(false));
        *g = Some(flag.clone());
        Ok(flag)
    }

    fn terminar(&self) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// Pede o cancelamento do clone em andamento; `false` se não há nenhum.
    pub fn cancelar(&self) -> bool {
        match self.0.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            Some(f) => {
                f.store(true, Ordering::SeqCst);
                true
            }
            None => false,
        }
    }
}

/// Clona cada repositório em `base/<nome>`, um de cada vez; a falha de um não
/// impede os outros. Cancelar interrompe o que está clonando (apagando a pasta
/// parcial) e não começa os que faltam; os já clonados ficam.
pub fn clonar_todos(
    f: &Ferramentas,
    repos: &[RepositorioCodigo],
    base: &Path,
    cancelar: &AtomicBool,
    avisar: &mut dyn FnMut(EventoClone),
) -> Vec<ResultadoClone> {
    let mut nomes = std::collections::HashSet::new();
    repos
        .iter()
        .enumerate()
        .map(|(indice, repo)| {
            avisar(EventoClone::Inicio { indice });
            let feito = (|| {
                repo.validar(indice + 1)?;
                if !nomes.insert(cba_repos::clone::nome_da_pasta(repo).to_lowercase()) {
                    return Err(format!(
                        "dois repositórios iriam para a mesma pasta ({}): clone-os em pastas \
                         base diferentes",
                        cba_repos::clone::nome_da_pasta(repo)
                    ));
                }
                let token =
                    token_do_repositorio(repo, f.chaveiro.as_ref()).map_err(|e| e.to_string())?;
                clonar(
                    &f.git,
                    repo,
                    base,
                    token.as_ref(),
                    cancelar,
                    &mut |p: Progresso| {
                        avisar(EventoClone::Progresso {
                            indice,
                            etapa: p.etapa,
                            percentual: p.percentual,
                        })
                    },
                )
            })();
            match feito {
                Ok(pasta) => {
                    tracing::info!(repositorio = %repo.rotulo(), "clone concluído");
                    avisar(EventoClone::Concluido {
                        indice,
                        pasta: pasta.clone(),
                    });
                    ResultadoClone {
                        repositorio: RepositorioCodigo {
                            pasta: Some(pasta),
                            ..repo.clone()
                        },
                        erro: None,
                        cancelado: false,
                    }
                }
                Err(erro) if foi_cancelado(&erro) => {
                    tracing::info!(repositorio = %repo.rotulo(), "clone cancelado");
                    avisar(EventoClone::Cancelado { indice });
                    ResultadoClone {
                        repositorio: repo.clone(),
                        erro: Some("clone cancelado".into()),
                        cancelado: true,
                    }
                }
                Err(erro) => {
                    tracing::warn!(repositorio = %repo.rotulo(), "clone falhou");
                    avisar(EventoClone::Falhou {
                        indice,
                        erro: erro.clone(),
                    });
                    ResultadoClone {
                        repositorio: repo.clone(),
                        erro: Some(erro),
                        cancelado: false,
                    }
                }
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Comandos

fn dados() -> Result<DiretorioDados, String> {
    DiretorioDados::padrao().map_err(|e| format!("diretório de dados do app inacessível: {e}"))
}

async fn bloqueante<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| format!("falha interna: {e}"))?
}

#[tauri::command]
pub async fn pasta_clones_app() -> Result<Option<PathBuf>, String> {
    let dados = dados()?;
    bloqueante(move || pasta_clones(&dados)).await
}

#[tauri::command]
pub async fn definir_pasta_clones_app(pasta: String) -> Result<PathBuf, String> {
    let dados = dados()?;
    bloqueante(move || definir_pasta_clones(&dados, &pasta)).await
}

#[tauri::command]
pub async fn salvar_token_app(alvo: AlvoToken, token: String) -> Result<(), String> {
    let dados = dados()?;
    bloqueante(move || {
        guardar_token(
            &dados,
            Ferramentas::default().chaveiro.as_ref(),
            &alvo,
            &token,
        )
    })
    .await
}

#[tauri::command]
pub async fn apagar_token_app(alvo: AlvoToken) -> Result<(), String> {
    let dados = dados()?;
    bloqueante(move || remover_token(&dados, Ferramentas::default().chaveiro.as_ref(), &alvo)).await
}

#[tauri::command]
pub async fn tokens_guardados_app(alvos: Vec<AlvoToken>) -> Result<Vec<bool>, String> {
    bloqueante(move || tokens_guardados(Ferramentas::default().chaveiro.as_ref(), &alvos)).await
}

#[tauri::command]
pub async fn testar_acesso_app(
    repositorio: RepositorioCodigo,
    token: Option<String>,
) -> Result<(), String> {
    bloqueante(move || testar(&Ferramentas::default(), &repositorio, token.as_deref())).await
}

#[tauri::command]
pub async fn testar_jira_app(
    jira: cba_repos::JiraConfig,
    token: Option<String>,
) -> Result<cba_repos::prontidao::Integracao, String> {
    bloqueante(move || {
        Ok(testar_jira(
            &Ferramentas::default(),
            &jira,
            token.as_deref(),
        ))
    })
    .await
}

#[tauri::command]
pub async fn testar_demandas_app(
    tracker: cba_repos::TrackerConfig,
    token: Option<String>,
) -> Result<cba_repos::prontidao::Integracao, String> {
    bloqueante(move || {
        Ok(testar_demandas(
            &Ferramentas::default(),
            &tracker,
            token.as_deref(),
        ))
    })
    .await
}

#[tauri::command]
pub fn cancelar_clone_app(andamento: tauri::State<'_, Arc<CloneEmAndamento>>) -> bool {
    andamento.cancelar()
}

#[tauri::command]
pub async fn clonar_repositorios_app(
    andamento: tauri::State<'_, Arc<CloneEmAndamento>>,
    repositorios: Vec<RepositorioCodigo>,
    pasta_base: String,
    canal: Channel<EventoClone>,
) -> Result<Vec<ResultadoClone>, String> {
    let base = PathBuf::from(pasta_base.trim());
    if !base.is_absolute() {
        return Err(format!(
            "informe o caminho completo da pasta dos clones: {}",
            base.display()
        ));
    }
    let cancelar = andamento.iniciar()?;
    let a = andamento.inner().clone();
    let r = bloqueante(move || {
        Ok(clonar_todos(
            &Ferramentas::default(),
            &repositorios,
            &base,
            &cancelar,
            &mut |e| {
                let _ = canal.send(e);
            },
        ))
    })
    .await;
    a.terminar();
    r
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use cba_repos::chaveiro::ChaveiroMemoria;
    use cba_repos::{ForgeKind, OrigemToken};
    use std::process::Command;
    use std::sync::Arc;

    fn git(dir: &Path, args: &[&str]) {
        let s = Command::new("git")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .current_dir(dir)
            .status()
            .unwrap();
        assert!(s.success(), "git {args:?}");
    }

    fn origem(dir: &Path, nome: &str) -> String {
        let o = dir.join("origens").join(nome);
        std::fs::create_dir_all(&o).unwrap();
        git(&o, &["init", "-q"]);
        std::fs::write(o.join("leia-me.md"), nome).unwrap();
        git(&o, &["add", "-A"]);
        git(&o, &["commit", "-q", "-m", "base"]);
        format!("file://{}", o.display())
    }

    #[test]
    fn tokens_por_host_e_por_repositorio_sem_devolver_o_valor() {
        let c = ChaveiroMemoria::default();
        let global = AlvoToken {
            host: "gitlab.example.com".into(),
            caminho: None,
        };
        let proprio = AlvoToken {
            host: "github.com".into(),
            caminho: Some("o/web".into()),
        };
        salvar_token(&c, &global, " glpat-1 ").unwrap();
        assert_eq!(
            tokens_guardados(&c, &[global.clone(), proprio.clone()]).unwrap(),
            [true, false]
        );
        salvar_token(&c, &proprio, "ghp-2").unwrap();
        let repo = RepositorioCodigo {
            caminho: "O/Web".into(),
            token: OrigemToken::Proprio,
            ..Default::default()
        };
        assert_eq!(
            token_do_repositorio(&repo, &c).unwrap().unwrap().expose(),
            "ghp-2"
        );
        apagar_token(&c, &proprio).unwrap();
        assert_eq!(
            tokens_guardados(&c, std::slice::from_ref(&proprio)).unwrap(),
            [false]
        );
        assert!(salvar_token(&c, &global, "  ").is_err());
        let ruim = AlvoToken {
            host: "https://x".into(),
            caminho: None,
        };
        assert!(salvar_token(&c, &ruim, "t").is_err());
    }

    #[test]
    fn clona_gitlab_com_token_global_e_github_com_token_proprio() {
        let d = tempfile::tempdir().unwrap();
        let raiz = dunce::canonicalize(d.path()).unwrap();
        let chaveiro = Arc::new(ChaveiroMemoria::default());
        chaveiro
            .gravar(
                &conta_global("gitlab.example.com"),
                &Secret::new("glpat-global"),
            )
            .unwrap();
        let web = RepositorioCodigo {
            caminho: "o/web".into(),
            url_clone: origem(&raiz, "web"),
            token: OrigemToken::Proprio,
            ..Default::default()
        };
        chaveiro
            .gravar(&conta_propria(&web), &Secret::new("ghp-proprio"))
            .unwrap();
        let legado = RepositorioCodigo {
            forja: ForgeKind::Gitlab,
            host: "gitlab.example.com".into(),
            caminho: "g/legado".into(),
            url_clone: origem(&raiz, "legado"),
            ..Default::default()
        };
        let quebrado = RepositorioCodigo {
            caminho: "o/nada".into(),
            url_clone: format!("file://{}/nada", raiz.display()),
            ..Default::default()
        };
        let f = Ferramentas {
            chaveiro,
            ..Default::default()
        };
        let mut eventos = Vec::new();
        let base = raiz.join("clones");
        let r = clonar_todos(
            &f,
            &[legado, web, quebrado],
            &base,
            &AtomicBool::new(false),
            &mut |e| eventos.push(e),
        );
        assert_eq!(
            r[0].repositorio.pasta.as_deref(),
            Some(base.join("legado").as_path())
        );
        assert_eq!(
            r[1].repositorio.pasta.as_deref(),
            Some(base.join("web").as_path())
        );
        assert!(r[2].erro.is_some() && r[2].repositorio.pasta.is_none());
        assert!(eventos.contains(&EventoClone::Inicio { indice: 2 }));
        assert!(
            eventos
                .iter()
                .any(|e| matches!(e, EventoClone::Falhou { indice: 2, .. }))
        );
        // Nenhum token no .git/config, nos eventos nem nos resultados.
        for nome in ["legado", "web"] {
            let cfg = std::fs::read_to_string(base.join(nome).join(".git/config")).unwrap();
            assert!(!cfg.contains("glpat") && !cfg.contains("ghp-"), "{cfg}");
        }
        let tudo = format!("{eventos:?}{r:?}{}", serde_json::to_string(&r).unwrap());
        assert!(!tudo.contains("glpat") && !tudo.contains("ghp-"), "{tudo}");
    }

    #[test]
    fn cancelar_interrompe_o_clone_e_nao_comeca_os_que_faltam() {
        let d = tempfile::tempdir().unwrap();
        let raiz = dunce::canonicalize(d.path()).unwrap();
        let base = raiz.join("clones");
        let repo = |nome: &str| RepositorioCodigo {
            caminho: format!("o/{nome}"),
            url_clone: origem(&raiz, nome),
            ..Default::default()
        };
        let primeiro = repo("primeiro");
        let segundo = repo("segundo");
        let terceiro = repo("terceiro");
        let f = Ferramentas {
            chaveiro: Arc::new(ChaveiroMemoria::default()),
            ..Default::default()
        };
        // Pede o cancelamento assim que o segundo começa: o primeiro já ficou pronto.
        let cancelar = AtomicBool::new(false);
        let mut eventos = Vec::new();
        let r = clonar_todos(
            &f,
            &[primeiro, segundo, terceiro],
            &base,
            &cancelar,
            &mut |e| {
                if e == (EventoClone::Inicio { indice: 1 }) {
                    cancelar.store(true, Ordering::SeqCst);
                }
                eventos.push(e)
            },
        );
        assert!(r[0].erro.is_none() && !r[0].cancelado);
        assert!(r[1].cancelado && r[2].cancelado);
        assert!(r[1].repositorio.pasta.is_none());
        assert!(eventos.contains(&EventoClone::Cancelado { indice: 1 }));
        assert!(eventos.contains(&EventoClone::Cancelado { indice: 2 }));
        // O pronto fica; o que foi cancelado não deixa pasta.
        assert!(base.join("primeiro/leia-me.md").exists());
        assert!(!base.join("segundo").exists() && !base.join("terceiro").exists());
        // Só um clone por vez, e o cancelamento só vale com um em andamento.
        let andamento = CloneEmAndamento::default();
        assert!(!andamento.cancelar());
        let flag = andamento.iniciar().unwrap();
        assert!(andamento.iniciar().is_err());
        assert!(andamento.cancelar() && flag.load(Ordering::SeqCst));
        andamento.terminar();
        assert!(andamento.iniciar().is_ok());
    }

    #[test]
    fn testa_o_jira_com_o_token_digitado_ou_o_do_chaveiro() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let jira_bin = d.path().join("jira");
        std::fs::write(
            &jira_bin,
            "#!/bin/sh\ncase \"$1\" in version) echo 1.7;; me) [ \"$JIRA_API_TOKEN\" = tok ] && echo ana || exit 1;; serverinfo) echo 9;; esac\n",
        )
        .unwrap();
        std::fs::set_permissions(&jira_bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        let yml = d.path().join("jira.yml");
        std::fs::write(&yml, "server: https://jira.example.com\n").unwrap();
        let jira = cba_repos::JiraConfig {
            url: "https://jira.example.com".into(),
            project_key: "PROJ".into(),
            config_file: yml.display().to_string(),
            ..Default::default()
        };
        let chaveiro = Arc::new(ChaveiroMemoria::default());
        let f = Ferramentas {
            jira: jira_bin,
            chaveiro: chaveiro.clone(),
            ..Default::default()
        };
        assert!(!testar_jira(&f, &jira, None).pronta());
        let i = testar_jira(&f, &jira, Some("tok"));
        assert!(i.pronta(), "{i:?}");
        assert!(!format!("{i:?}").contains("tok\""));
        // O token digitado não foi gravado no chaveiro de verdade.
        assert!(!testar_jira(&f, &jira, None).pronta());
        chaveiro
            .gravar(&conta_global("jira.example.com"), &Secret::new("tok"))
            .unwrap();
        assert!(testar_jira(&f, &jira, None).pronta());
    }

    #[test]
    fn pasta_dos_clones_nas_preferencias() {
        let d = tempfile::tempdir().unwrap();
        let dados = DiretorioDados::em(d.path().join("dados"));
        assert_eq!(pasta_clones(&dados).unwrap(), pasta_clones_sugerida());
        assert!(definir_pasta_clones(&dados, "relativa").is_err());
        let p = d.path().join("clones");
        definir_pasta_clones(&dados, p.to_str().unwrap()).unwrap();
        assert_eq!(pasta_clones(&dados).unwrap(), Some(p));
    }
}
