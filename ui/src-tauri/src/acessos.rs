//! Seção "Acessos" das configurações (#193): os tokens (PAT) do GitHub e do
//! GitLab guardados no chaveiro do sistema, globais por host ou próprios de um
//! repositório, o comando que imprime o token no lugar do token guardado, e o
//! resultado do último "Testar" (com a validade, quando a forja informa).
//!
//! Nada aqui devolve o token para a tela: só se há token, o comando (que não é
//! segredo) e o resultado do teste, cujas mensagens passam pelo `cite` do
//! `cba-repos` (o valor vira `***`). Os hosts acrescentados à mão e os testes
//! ficam nas preferências do app; o token e o comando, no chaveiro.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use cba_core::dados::DiretorioDados;
use cba_repos::acessos::{ErroVerificacao, testar_acesso_repositorio, verificar_token_host};
use cba_repos::chaveiro::{
    Chaveiro, comando_global, conta_comando_global, conta_global, token_do_repositorio,
    token_global,
};
use cba_repos::clone::testar_acesso;
use cba_repos::demanda::Ferramentas;
use cba_repos::{ForgeKind, RepositorioCodigo, Secret};
use serde::{Deserialize, Serialize};

use crate::clones::AlvoToken;
use crate::primeiro_uso::Preferencias;

/// Host acrescentado em "+ Adicionar host" (os dos projetos a tela já conhece).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostCadastrado {
    pub host: String,
    pub forja: ForgeKind,
}

/// Resultado do último "Testar" de um token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TesteToken {
    pub ok: bool,
    /// Quando (milissegundos desde 1970, UTC).
    pub quando: u64,
    /// Por que falhou; sem o token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mensagem: Option<String>,
    /// Dono do token, quando a forja informa.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usuario: Option<String>,
    /// Validade (`AAAA-MM-DD`), quando a forja informa.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expira: Option<String>,
}

/// O que as preferências guardam dos acessos.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcessosSalvos {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hosts: Vec<HostCadastrado>,
    /// Conta no chaveiro (`host:…`, `repo:…`) → último teste.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub testes: BTreeMap<String, TesteToken>,
}

impl AcessosSalvos {
    pub fn vazio(&self) -> bool {
        self.hosts.is_empty() && self.testes.is_empty()
    }
}

/// Situação do token de um alvo, para a tela: nunca o token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoToken {
    /// Há token guardado no chaveiro.
    pub guardado: bool,
    /// O comando que imprime o token global do host (só no alvo de host).
    pub comando: Option<String>,
    pub teste: Option<TesteToken>,
}

fn agora() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn host_valido(host: &str) -> Result<String, String> {
    AlvoToken {
        host: host.into(),
        caminho: None,
    }
    .conta()?;
    Ok(host.trim().to_ascii_lowercase())
}

fn alterar(dados: &DiretorioDados, f: impl FnOnce(&mut AcessosSalvos)) -> Result<(), String> {
    crate::travado::alterar(dados, cba_core::eventos::Mudanca::Configuracao, || {
        let mut prefs = Preferencias::ler(dados)?;
        f(&mut prefs.acessos);
        prefs.gravar(dados)
    })
}

/// Hosts acrescentados à mão.
pub fn hosts_cadastrados(dados: &DiretorioDados) -> Result<Vec<HostCadastrado>, String> {
    Ok(Preferencias::ler(dados)?.acessos.hosts)
}

/// Acrescenta um host à lista (sem token ainda); repetido, troca a forja.
pub fn adicionar_host(
    dados: &DiretorioDados,
    host: &str,
    forja: ForgeKind,
) -> Result<HostCadastrado, String> {
    let host = host_valido(host)?;
    let novo = HostCadastrado { host, forja };
    alterar(dados, |a| {
        a.hosts.retain(|h| h.host != novo.host);
        a.hosts.push(novo.clone());
    })?;
    Ok(novo)
}

/// Remove o acesso do host: o token e o comando do chaveiro, o último teste e
/// o host da lista dos acrescentados. Os repositórios com token próprio não
/// mudam.
pub fn remover_host(
    dados: &DiretorioDados,
    chaveiro: &dyn Chaveiro,
    host: &str,
) -> Result<(), String> {
    let host = host_valido(host)?;
    chaveiro.apagar(&conta_global(&host))?;
    chaveiro.apagar(&conta_comando_global(&host))?;
    alterar(dados, |a| {
        a.hosts.retain(|h| h.host != host);
        a.testes.remove(&conta_global(&host));
    })?;
    tracing::info!(host = %host, "acesso do host removido");
    Ok(())
}

/// Usa um comando que imprime o token global do host, no lugar do token
/// guardado (que é apagado). O último teste deixa de valer.
pub fn definir_comando_host(
    dados: &DiretorioDados,
    chaveiro: &dyn Chaveiro,
    host: &str,
    comando: &str,
) -> Result<(), String> {
    let host = host_valido(host)?;
    let comando = comando.trim();
    if comando.is_empty() {
        return Err(
            "informe o comando que imprime o token (ex.: pass show github | head -1)".into(),
        );
    }
    chaveiro.gravar(&conta_comando_global(&host), &Secret::new(comando))?;
    chaveiro.apagar(&conta_global(&host))?;
    esquecer_teste(dados, &conta_global(&host))?;
    avisar_telas(dados);
    tracing::info!(host = %host, "comando do token do host definido");
    Ok(())
}

/// Apaga o token guardado e o comando do host, mas mantém o host na lista (ao
/// contrário de [`remover_host`]). O último teste deixa de valer.
pub fn apagar_token_host(
    dados: &DiretorioDados,
    chaveiro: &dyn Chaveiro,
    host: &str,
) -> Result<(), String> {
    let host = host_valido(host)?;
    chaveiro.apagar(&conta_global(&host))?;
    chaveiro.apagar(&conta_comando_global(&host))?;
    esquecer_teste(dados, &conta_global(&host))?;
    avisar_telas(dados);
    tracing::info!(host = %host, "token do host apagado");
    Ok(())
}

/// Avisa as telas abertas (e o app, que esvazia o cache de credenciais) de que
/// um token mudou no chaveiro: gravar no chaveiro não passa pela trava da
/// configuração, então o aviso é explícito.
pub fn avisar_telas(dados: &DiretorioDados) {
    cba_core::configuracao::notificar(dados, cba_core::eventos::Mudanca::Configuracao);
}

/// O token do alvo mudou: o último teste deixa de valer.
pub fn esquecer_teste(dados: &DiretorioDados, conta: &str) -> Result<(), String> {
    let prefs = Preferencias::ler(dados)?;
    if !prefs.acessos.testes.contains_key(conta) {
        return Ok(());
    }
    alterar(dados, |a| {
        a.testes.remove(conta);
    })
}

/// Para cada alvo: se há token guardado, o comando do host e o último teste.
pub fn estado_tokens(
    dados: &DiretorioDados,
    chaveiro: &dyn Chaveiro,
    alvos: &[AlvoToken],
) -> Result<Vec<EstadoToken>, String> {
    let testes = Preferencias::ler(dados)?.acessos.testes;
    alvos
        .iter()
        .map(|a| {
            let conta = a.conta()?;
            let global = a.caminho.as_deref().is_none_or(|c| c.trim().is_empty());
            Ok(EstadoToken {
                guardado: chaveiro.ler(&conta)?.is_some(),
                comando: if global {
                    comando_global(&a.host, chaveiro)?
                } else {
                    None
                },
                teste: testes.get(&conta).cloned(),
            })
        })
        .collect()
}

fn registrar(
    dados: &DiretorioDados,
    conta: String,
    teste: TesteToken,
) -> Result<TesteToken, String> {
    let t = teste.clone();
    alterar(dados, |a| {
        a.testes.insert(conta, t);
    })?;
    Ok(teste)
}

fn falhou(mensagem: String) -> TesteToken {
    TesteToken {
        ok: false,
        quando: agora(),
        mensagem: Some(mensagem),
        usuario: None,
        expira: None,
    }
}

/// Testa o token global do host (o guardado ou o do comando) na API da forja e
/// guarda o resultado. Sem a CLI da forja (`gh`, `glab`), testa pelo git num
/// repositório que usa o host (`exemplo`), quando houver.
pub fn testar_host(
    dados: &DiretorioDados,
    f: &Ferramentas,
    host: &str,
    forja: ForgeKind,
    exemplo: Option<&RepositorioCodigo>,
) -> Result<TesteToken, String> {
    let host = host_valido(host)?;
    let teste = match token_global(&host, forja.label(), f.chaveiro.as_ref()) {
        Err(e) => falhou(e.to_string()),
        Ok(None) => falhou(format!("nenhum token guardado para {host}")),
        Ok(Some(token)) => match verificar_token_host(forja, &host, &token, f) {
            Ok(v) => TesteToken {
                ok: true,
                quando: agora(),
                mensagem: None,
                usuario: v.usuario,
                expira: v.expira,
            },
            Err(ErroVerificacao::SemFerramenta(cli)) => match exemplo {
                Some(r) => match testar_acesso(&f.git, r, Some(&token)) {
                    Ok(()) => TesteToken {
                        ok: true,
                        quando: agora(),
                        mensagem: None,
                        usuario: None,
                        expira: None,
                    },
                    Err(e) => falhou(e),
                },
                None => falhou(format!(
                    "{cli} não encontrado: instale-o para testar o token de {host}"
                )),
            },
            Err(e) => falhou(format!("{}: {e}", forja.label())),
        },
    };
    tracing::info!(host = %host, ok = teste.ok, "token do host testado");
    registrar(dados, conta_global(&host), teste)
}

/// Testa o acesso de leitura de um repositório com o token dele (próprio,
/// comando ou global do host), na API da forja e no git, e guarda o resultado na conta do token próprio.
pub fn testar_repositorio(
    dados: &DiretorioDados,
    f: &Ferramentas,
    repo: &RepositorioCodigo,
) -> Result<TesteToken, String> {
    let teste = match token_do_repositorio(repo, f.chaveiro.as_ref()) {
        Err(e) => falhou(e.to_string()),
        Ok(token) => match testar_acesso_repositorio(f, repo, token.as_ref()) {
            Ok(()) => TesteToken {
                ok: true,
                quando: agora(),
                mensagem: None,
                usuario: None,
                expira: None,
            },
            Err(e) => falhou(e),
        },
    };
    tracing::info!(repositorio = %repo.rotulo(), ok = teste.ok, "token do repositório testado");
    registrar(dados, cba_repos::chaveiro::conta_propria(repo), teste)
}

// ---------------------------------------------------------------------------
// Hosts conhecidos e alvos de teste (a mesma regra da seção Acessos da tela)

/// Um uso do token global de um host: um repositório de código ou as issues.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsoHost {
    pub projeto_id: String,
    pub projeto_nome: String,
    /// Último trecho do caminho do repositório, ou "issues".
    pub rotulo: String,
}

/// Um host com token global: `github.com`, os dos repositórios e das issues dos
/// projetos e os acrescentados à mão. Espelha `hostsDosProjetos` (`acessos.ts`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostConhecido {
    pub host: String,
    pub forja: ForgeKind,
    pub usos: Vec<UsoHost>,
    /// Acrescentado à mão (não vem dos projetos).
    pub extra: bool,
    /// Um repositório do host que usa o token global, para testar pelo git.
    #[serde(skip)]
    pub exemplo: Option<RepositorioCodigo>,
}

/// O GitHub só em `github.com`; qualquer outro host é GitLab (`forjaDoHost`).
pub fn forja_do_host(host: &str) -> ForgeKind {
    if host.trim().eq_ignore_ascii_case("github.com") {
        ForgeKind::Github
    } else {
        ForgeKind::Gitlab
    }
}

/// Os hosts com token global, na ordem da tela: `github.com`, os dos projetos e,
/// por fim, os acrescentados à mão.
pub fn hosts_conhecidos(dados: &DiretorioDados) -> Result<Vec<HostConhecido>, String> {
    let projetos = cba_index::Cadastro::em(dados.projetos())
        .listar()
        .map_err(|e| e.to_string())?;
    let mut hosts: Vec<HostConhecido> = Vec::new();
    fn obter<'a>(
        hosts: &'a mut Vec<HostConhecido>,
        host: &str,
        forja: ForgeKind,
        extra: bool,
    ) -> &'a mut HostConhecido {
        let h = host.trim().to_ascii_lowercase();
        let i = match hosts.iter().position(|x| x.host == h) {
            Some(i) => i,
            None => {
                hosts.push(HostConhecido {
                    host: h,
                    forja,
                    usos: Vec::new(),
                    extra,
                    exemplo: None,
                });
                hosts.len() - 1
            }
        };
        &mut hosts[i]
    }
    obter(&mut hosts, "github.com", ForgeKind::Github, false);
    for p in &projetos {
        let uso = |rotulo: String| UsoHost {
            projeto_id: p.id.clone(),
            projeto_nome: p.nome.clone(),
            rotulo,
        };
        for c in &p.repositorios.codigo {
            if c.host.trim().is_empty() {
                continue;
            }
            let item = obter(&mut hosts, &c.host, c.forja, false);
            if c.token != cba_repos::OrigemToken::Global {
                continue;
            }
            let rotulo = c
                .caminho
                .split('/')
                .rfind(|t| !t.is_empty())
                .unwrap_or(&c.caminho)
                .to_string();
            item.usos.push(uso(rotulo));
            item.exemplo.get_or_insert_with(|| c.clone());
        }
        match &p.repositorios.tracker {
            Some(cba_repos::TrackerConfig::Gitlab(t)) if !t.host.trim().is_empty() => {
                let item = obter(&mut hosts, &t.host, ForgeKind::Gitlab, false);
                if t.credential_cmd.trim().is_empty() {
                    item.usos.push(uso("issues".into()));
                }
            }
            Some(cba_repos::TrackerConfig::Github(_)) => {
                obter(&mut hosts, "github.com", ForgeKind::Github, false)
                    .usos
                    .push(uso("issues".into()));
            }
            _ => {}
        }
    }
    for e in hosts_cadastrados(dados)? {
        let item = obter(&mut hosts, &e.host, e.forja, true);
        if item.usos.is_empty() {
            item.forja = e.forja;
        }
    }
    Ok(hosts)
}

/// Os repositórios de código com token próprio ou comando, que têm precedência
/// sobre o do host: `(projeto, repositório)`.
pub fn repositorios_com_token_proprio(
    dados: &DiretorioDados,
) -> Result<Vec<(String, RepositorioCodigo)>, String> {
    let projetos = cba_index::Cadastro::em(dados.projetos())
        .listar()
        .map_err(|e| e.to_string())?;
    Ok(projetos
        .into_iter()
        .flat_map(|p| {
            let id = p.id;
            p.repositorios
                .codigo
                .into_iter()
                .filter(|c| c.token != cba_repos::OrigemToken::Global)
                .map(move |c| (id.clone(), c))
        })
        .collect())
}

/// O repositório de código cadastrado em algum projeto com esse `host` e
/// `caminho`.
pub fn repositorio_cadastrado(
    dados: &DiretorioDados,
    alvo: &AlvoToken,
) -> Result<Option<RepositorioCodigo>, String> {
    alvo.conta()?;
    let procurado = RepositorioCodigo {
        host: alvo.host.clone(),
        caminho: alvo.caminho.clone().unwrap_or_default(),
        ..Default::default()
    }
    .chave();
    Ok(cba_index::Cadastro::em(dados.projetos())
        .listar()
        .map_err(|e| e.to_string())?
        .into_iter()
        .flat_map(|p| p.repositorios.codigo)
        .find(|c| c.chave() == procurado))
}

/// O repositório `alvo` (`host` + `caminho`) para testar: o cadastrado em algum
/// projeto, com a origem do token que ele usa; sem cadastro, um repositório
/// avulso, que usa o token só dele se houver, senão o do host.
pub fn repositorio_para_teste(
    dados: &DiretorioDados,
    chaveiro: &dyn Chaveiro,
    alvo: &AlvoToken,
) -> Result<RepositorioCodigo, String> {
    if let Some(r) = repositorio_cadastrado(dados, alvo)? {
        return Ok(r);
    }
    Ok(RepositorioCodigo {
        forja: forja_do_host(&alvo.host),
        host: alvo.host.trim().to_ascii_lowercase(),
        caminho: alvo
            .caminho
            .as_deref()
            .unwrap_or_default()
            .trim()
            .trim_matches('/')
            .to_string(),
        token: if chaveiro.ler(&alvo.conta()?)?.is_some() {
            cba_repos::OrigemToken::Proprio
        } else {
            cba_repos::OrigemToken::Global
        },
        ..Default::default()
    })
}

/// Por que um teste de token falhou, a partir da mensagem (que já vem sem o
/// token): o `cba admin acesso testar` separa o token recusado do host que não
/// respondeu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FalhaTeste {
    /// A forja respondeu e recusou o token (inválido, expirado, revogado, sem
    /// permissão).
    Recusado,
    /// Não houve resposta: DNS, conexão, tempo, TLS.
    Inacessivel,
    /// A forja respondeu, mas o repositório não existe ou o token não o enxerga.
    NaoEncontrado,
    Outra,
}

pub fn classificar_falha(mensagem: &str) -> FalhaTeste {
    let t = mensagem.to_lowercase();
    let tem = |ps: &[&str]| ps.iter().any(|p| t.contains(p));
    // "gh não encontrado: instale-o…": falta a ferramenta, não o repositório.
    if tem(&["instale"]) {
        return FalhaTeste::Outra;
    }
    // A rede vem primeiro: uma falha de conexão pode citar a URL com "403" ou
    // "token" sem que a forja tenha respondido.
    if tem(&[
        "não respondeu a tempo",
        "host não encontrado",
        "could not resolve",
        "no such host",
        "dial tcp",
        "connection refused",
        "connection reset",
        "connection timed out",
        "timed out",
        "network is unreachable",
        "no route to host",
        "failed to connect",
        "error connecting",
        "x509",
        "ssl certificate",
        "tls handshake",
        "tls:",
    ]) {
        return FalhaTeste::Inacessivel;
    }
    if tem(&[
        "401",
        "403",
        "bad credentials",
        "unauthorized",
        "forbidden",
        "authentication failed",
        "recusou o token",
        "recusou a",
        "acesso negado",
        "negou o acesso",
        "revogado",
        "expirou",
        "invalid token",
        "token inválido",
    ]) {
        return FalhaTeste::Recusado;
    }
    if tem(&[
        "404",
        "not found",
        "não encontrou",
        "repositório não encontrado",
    ]) {
        return FalhaTeste::NaoEncontrado;
    }
    FalhaTeste::Outra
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
pub async fn hosts_acessos_app() -> Result<Vec<HostCadastrado>, String> {
    let dados = dados()?;
    bloqueante(move || hosts_cadastrados(&dados)).await
}

#[tauri::command]
pub async fn adicionar_host_acesso_app(
    host: String,
    forja: ForgeKind,
) -> Result<HostCadastrado, String> {
    let dados = dados()?;
    bloqueante(move || adicionar_host(&dados, &host, forja)).await
}

#[tauri::command]
pub async fn remover_host_acesso_app(host: String) -> Result<(), String> {
    let dados = dados()?;
    bloqueante(move || remover_host(&dados, Ferramentas::default().chaveiro.as_ref(), &host)).await
}

#[tauri::command]
pub async fn definir_comando_host_app(host: String, comando: String) -> Result<(), String> {
    let dados = dados()?;
    bloqueante(move || {
        definir_comando_host(
            &dados,
            Ferramentas::default().chaveiro.as_ref(),
            &host,
            &comando,
        )
    })
    .await
}

#[tauri::command]
pub async fn estado_tokens_app(alvos: Vec<AlvoToken>) -> Result<Vec<EstadoToken>, String> {
    let dados = dados()?;
    bloqueante(move || estado_tokens(&dados, Ferramentas::default().chaveiro.as_ref(), &alvos))
        .await
}

#[tauri::command]
pub async fn testar_token_host_app(
    host: String,
    forja: ForgeKind,
    exemplo: Option<RepositorioCodigo>,
) -> Result<TesteToken, String> {
    let dados = dados()?;
    bloqueante(move || {
        testar_host(
            &dados,
            &Ferramentas::default(),
            &host,
            forja,
            exemplo.as_ref(),
        )
    })
    .await
}

#[tauri::command]
pub async fn testar_token_repositorio_app(
    repositorio: RepositorioCodigo,
) -> Result<TesteToken, String> {
    let dados = dados()?;
    bloqueante(move || testar_repositorio(&dados, &Ferramentas::default(), &repositorio)).await
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use cba_repos::OrigemToken;
    use cba_repos::chaveiro::{ChaveiroMemoria, conta_propria};
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    fn script(dir: &Path, nome: &str, corpo: &str) -> PathBuf {
        let p = dir.join(nome);
        std::fs::write(&p, format!("#!/bin/sh\n{corpo}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    fn global(host: &str) -> AlvoToken {
        AlvoToken {
            host: host.into(),
            caminho: None,
        }
    }

    #[test]
    fn testar_o_host_guarda_o_resultado_e_a_validade_sem_o_token() {
        let d = tempfile::tempdir().unwrap();
        let dados = DiretorioDados::em(d.path().join("dados"));
        let gh = script(
            d.path(),
            "gh",
            r#"[ "$GH_TOKEN" = "ghp-novo" ] || { echo "Bad credentials $GH_TOKEN (HTTP 401)" >&2; exit 1; }
printf 'HTTP/2.0 200 OK\ngithub-authentication-token-expiration: 2027-03-01 00:00:00 UTC\n\n{"login":"ana"}'"#,
        );
        let chaveiro = Arc::new(ChaveiroMemoria::default());
        let f = Ferramentas {
            gh,
            chaveiro: chaveiro.clone(),
            ..Default::default()
        };
        let sem = testar_host(&dados, &f, "github.com", ForgeKind::Github, None).unwrap();
        assert!(!sem.ok);
        chaveiro
            .gravar(&conta_global("github.com"), &Secret::new("ghp-velho"))
            .unwrap();
        let ruim = testar_host(&dados, &f, "github.com", ForgeKind::Github, None).unwrap();
        assert!(!ruim.ok);
        let msg = ruim.mensagem.clone().unwrap();
        assert!(
            msg.contains("Bad credentials") && !msg.contains("ghp-velho"),
            "{msg}"
        );
        // Trocar o token (como o "Trocar token" faz) vale na hora.
        chaveiro
            .gravar(&conta_global("github.com"), &Secret::new("ghp-novo"))
            .unwrap();
        let bom = testar_host(&dados, &f, "GitHub.com", ForgeKind::Github, None).unwrap();
        assert!(bom.ok);
        assert_eq!(bom.expira.as_deref(), Some("2027-03-01"));
        assert_eq!(bom.usuario.as_deref(), Some("ana"));
        let estado = estado_tokens(&dados, chaveiro.as_ref(), &[global("github.com")]).unwrap();
        assert!(estado[0].guardado);
        assert_eq!(estado[0].teste.as_ref(), Some(&bom));
        // Nada do que vai para a tela nem das preferências tem o token.
        let tudo = format!(
            "{}{}",
            serde_json::to_string(&estado).unwrap(),
            std::fs::read_to_string(Preferencias::arquivo(&dados)).unwrap()
        );
        assert!(!tudo.contains("ghp-"), "{tudo}");
    }

    #[test]
    fn comando_do_host_substitui_o_token_e_remover_apaga_tudo() {
        let d = tempfile::tempdir().unwrap();
        let dados = DiretorioDados::em(d.path().join("dados"));
        let c = ChaveiroMemoria::default();
        let h = adicionar_host(&dados, " GitLab.Example.com ", ForgeKind::Gitlab).unwrap();
        assert_eq!(h.host, "gitlab.example.com");
        adicionar_host(&dados, "gitlab.example.com", ForgeKind::Gitlab).unwrap();
        assert_eq!(hosts_cadastrados(&dados).unwrap().len(), 1);
        assert!(adicionar_host(&dados, "https://x", ForgeKind::Gitlab).is_err());

        c.gravar(&conta_global("gitlab.example.com"), &Secret::new("glpat"))
            .unwrap();
        assert!(definir_comando_host(&dados, &c, "gitlab.example.com", "  ").is_err());
        definir_comando_host(&dados, &c, "gitlab.example.com", "echo do-comando").unwrap();
        let e = estado_tokens(&dados, &c, &[global("gitlab.example.com")]).unwrap();
        assert!(!e[0].guardado);
        assert_eq!(e[0].comando.as_deref(), Some("echo do-comando"));
        // Os repositórios do host passam a usar o comando; o próprio continua valendo.
        let repo = RepositorioCodigo {
            forja: ForgeKind::Gitlab,
            host: "gitlab.example.com".into(),
            caminho: "g/app".into(),
            token: OrigemToken::Global,
            ..Default::default()
        };
        assert_eq!(
            token_do_repositorio(&repo, &c).unwrap().unwrap().expose(),
            "do-comando"
        );
        let proprio = RepositorioCodigo {
            caminho: "g/outro".into(),
            token: OrigemToken::Proprio,
            ..repo.clone()
        };
        c.gravar(&conta_propria(&proprio), &Secret::new("so-dele"))
            .unwrap();

        remover_host(&dados, &c, "gitlab.example.com").unwrap();
        assert!(hosts_cadastrados(&dados).unwrap().is_empty());
        assert!(token_do_repositorio(&repo, &c).unwrap().is_none());
        assert_eq!(
            token_do_repositorio(&proprio, &c)
                .unwrap()
                .unwrap()
                .expose(),
            "so-dele"
        );
    }

    #[test]
    fn classifica_a_falha_do_teste_pelas_mensagens_reais() {
        use FalhaTeste::*;
        let casos = [
            (
                "GitHub: recusou o token: gh: Bad credentials (HTTP 401)",
                Recusado,
            ),
            (
                "GitLab: o GitLab diz que o token foi revogado ou expirou",
                Recusado,
            ),
            (
                "a API do GitHub recusou o token (inválido, expirado ou revogado) (HTTP 401)",
                Recusado,
            ),
            (
                "a API do GitLab negou o acesso: o token não tem permissão de leitura (403)",
                Recusado,
            ),
            (
                "acesso negado: confira o token (precisa de permissão de leitura do repositório)",
                Recusado,
            ),
            (
                "GitHub: o servidor não respondeu a tempo: confira o host e a rede",
                Inacessivel,
            ),
            (
                "host não encontrado: confira a URL e a rede (fatal: Could not resolve host: x)",
                Inacessivel,
            ),
            (
                "GitLab: recusou o token: Get \"https://gl.test/api/v4/user\": dial tcp: lookup gl.test: no such host",
                Inacessivel,
            ),
            (
                "GitHub: recusou o token: error connecting to api.github.com",
                Inacessivel,
            ),
            (
                "a API do GitHub não encontrou dono/web com este token (o repositório não existe ou o token não tem acesso a ele) (HTTP 404)",
                NaoEncontrado,
            ),
            (
                "repositório não encontrado (ou o token não tem acesso a ele)",
                NaoEncontrado,
            ),
            (
                "gh não encontrado: instale-o para testar o token de github.com",
                Outra,
            ),
            ("git não encontrado: instale o git e deixe-o no PATH", Outra),
            ("o git falhou sem mensagem", Outra),
        ];
        for (m, esperado) in casos {
            assert_eq!(classificar_falha(m), esperado, "{m}");
        }
    }

    #[test]
    fn apagar_o_token_do_host_mantem_o_host_na_lista() {
        let d = tempfile::tempdir().unwrap();
        let dados = DiretorioDados::em(d.path().join("dados"));
        let c = ChaveiroMemoria::default();
        adicionar_host(&dados, "gitlab.example.com", ForgeKind::Gitlab).unwrap();
        c.gravar(&conta_global("gitlab.example.com"), &Secret::new("glpat"))
            .unwrap();
        c.gravar(
            &conta_comando_global("gitlab.example.com"),
            &Secret::new("echo x"),
        )
        .unwrap();
        apagar_token_host(&dados, &c, "GitLab.Example.com").unwrap();
        assert!(
            c.ler(&conta_global("gitlab.example.com"))
                .unwrap()
                .is_none()
        );
        assert!(comando_global("gitlab.example.com", &c).unwrap().is_none());
        assert_eq!(hosts_cadastrados(&dados).unwrap().len(), 1);
    }

    #[test]
    fn testar_o_repositorio_registra_na_conta_do_token_proprio() {
        let d = tempfile::tempdir().unwrap();
        let dados = DiretorioDados::em(d.path().join("dados"));
        let c = Arc::new(ChaveiroMemoria::default());
        let f = Ferramentas {
            chaveiro: c.clone(),
            ..Default::default()
        };
        let repo = RepositorioCodigo {
            caminho: "o/web".into(),
            url_clone: format!("file://{}/nada", d.path().display()),
            token: OrigemToken::Proprio,
            ..Default::default()
        };
        // Sem o token próprio no chaveiro: falha, com a mensagem do cadastro.
        let t = testar_repositorio(&dados, &f, &repo).unwrap();
        assert!(!t.ok && t.mensagem.unwrap().contains("token só dele"));
        let alvo = AlvoToken {
            host: "github.com".into(),
            caminho: Some("o/web".into()),
        };
        let e = estado_tokens(&dados, c.as_ref(), &[alvo]).unwrap();
        assert!(e[0].teste.is_some() && e[0].comando.is_none());
    }
}
