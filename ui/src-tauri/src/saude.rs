//! Saúde do cadastro de um projeto (#192, #495): o checklist que a aba "Saúde do
//! cadastro" das configurações mostra, para o `cba admin projeto saude`.
//!
//! A tela calcula o checklist no frontend (`ui/src/saudeProjeto.ts`,
//! `itensDeSaude`), aos poucos, enquanto a prontidão e o ambiente ainda estão
//! sendo conferidos. Aqui fica a mesma regra, item a item e com os mesmos
//! textos. As duas são conferidas contra os mesmos casos
//! (`ui/src/saudeProjeto.casos.json`), pelo vitest e pelo `cargo test`: se uma
//! mudar sem a outra, um dos testes falha.

use cba_core::dados::DiretorioDados;
use cba_repos::demanda::Ferramentas;
use cba_repos::docs::DestinoDocs;
use cba_repos::prontidao::{Integracao, Passo, Prontidao, Situacao};
use cba_repos::{OrigemToken, RepositorioCodigo, TrackerConfig};
use cba_session::preparo::Preparador;
use serde::{Deserialize, Serialize};

use crate::configuracoes::ProjetoConfig;

/// Uma conferência que a tela faz ao abrir: ainda rodando (`undefined` na
/// tela), falhou (`null`) ou com o resultado.
#[derive(Debug, Clone, PartialEq)]
pub enum Conferencia<T> {
    Pendente,
    Falhou,
    Pronta(T),
}

impl<T> Conferencia<T> {
    fn pronta(&self) -> Option<&T> {
        match self {
            Conferencia::Pronta(t) => Some(t),
            _ => None,
        }
    }
}

impl<T> From<Result<T, String>> for Conferencia<T> {
    fn from(r: Result<T, String>) -> Self {
        r.map_or(Conferencia::Falhou, Conferencia::Pronta)
    }
}

/// `ok`: tudo certo; `problema`: conta como pendência; `neutro`: nada a fazer ou
/// ainda conferindo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EstadoItem {
    Ok,
    Problema,
    Neutro,
}

/// Um item do checklist, como a tela mostra.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemSaude {
    /// `codigo`, `demandas`, `docs`, `leitura` ou `agente`.
    pub id: String,
    pub estado: EstadoItem,
    pub titulo: String,
    pub texto: String,
    /// Rótulo do botão da tela que leva à aba certa.
    pub acao: String,
    /// Aba das configurações do projeto onde se conserta.
    pub aba: String,
    /// O conserto é o token global do host (Configurações › Acessos).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acessos: Option<bool>,
}

fn item(
    id: &str,
    estado: EstadoItem,
    titulo: impl Into<String>,
    texto: impl Into<String>,
    acao: &str,
    aba: &str,
) -> ItemSaude {
    ItemSaude {
        id: id.into(),
        estado,
        titulo: titulo.into(),
        texto: texto.into(),
        acao: acao.into(),
        aba: aba.into(),
        acessos: None,
    }
}

fn plural(n: usize, um: &str, varios: &str) -> String {
    format!("{n} {}", if n == 1 { um } else { varios })
}

fn passo_que_falhou(i: Option<&Integracao>) -> Option<&Passo> {
    i?.passos.iter().find(|p| p.situacao == Situacao::Falhou)
}

fn falhou(i: Option<&Integracao>) -> bool {
    passo_que_falhou(i).is_some()
}

/// O primeiro passo que falhou, com o detalhe (`Acesso de leitura: recusado`).
fn primeira_falha(i: Option<&Integracao>) -> Option<String> {
    let p = passo_que_falhou(i)?;
    Some(match p.detalhe.as_deref() {
        Some(d) if !d.is_empty() => format!("{}: {d}", p.rotulo),
        _ => p.rotulo.clone(),
    })
}

/// O problema é o próprio token (falta ou a API da forja o recusou), não a URL.
fn sem_token_valido(i: Option<&Integracao>) -> bool {
    matches!(
        passo_que_falhou(i).map(|p| p.id.as_str()),
        Some("credencial" | "token")
    )
}

/// As demandas usam o token global do host (o de Configurações › Acessos).
fn demandas_com_token_do_host(t: &TrackerConfig) -> bool {
    match t {
        TrackerConfig::Github(_) => true,
        TrackerConfig::Gitlab(g) => g.credential_cmd.trim().is_empty(),
        TrackerConfig::Jira(_) => false,
    }
}

/// Descrição curta da origem das demandas (`Jira FAT`, `GitHub Issues dono/repo`).
pub fn descrever_demandas(t: &TrackerConfig) -> String {
    match t {
        TrackerConfig::Jira(j) => format!("Jira {}", j.project_key),
        TrackerConfig::Github(g) => format!("GitHub Issues {}", g.repo),
        TrackerConfig::Gitlab(g) => format!("GitLab Issues {}", g.path),
    }
    .trim()
    .to_string()
}

/// `docs/negocio em GitHub dono/repo` ou `GitLab grupo/docs`.
pub fn descrever_destino(docs: &DestinoDocs, codigo: &[RepositorioCodigo]) -> String {
    let r = match docs {
        DestinoDocs::Repositorio { repositorio, .. } => Some(repositorio),
        DestinoDocs::Subpasta { codigo: chave, .. } => {
            let chave = chave.trim().to_lowercase();
            codigo.iter().find(|c| c.chave() == chave)
        }
    };
    let onde = match (r, docs) {
        (Some(r), _) => format!("{} {}", r.forja.label(), r.caminho),
        (None, DestinoDocs::Subpasta { codigo, .. }) => codigo.clone(),
        (None, DestinoDocs::Repositorio { .. }) => String::new(),
    };
    let sub = docs.subpasta().trim().trim_matches('/');
    if sub.is_empty() {
        onde
    } else {
        format!("{sub} em {onde}")
    }
}

/// O checklist da Saúde do cadastro, na ordem da tela. A prontidão traz uma
/// integração por repositório de código, na ordem do cadastro, depois a das
/// demandas e por último a do destino da documentação.
pub fn itens_de_saude(
    projeto: &ProjetoConfig,
    ambiente: &Conferencia<bool>,
    prontidao: &Conferencia<Prontidao>,
) -> Vec<ItemSaude> {
    use EstadoItem::{Neutro, Ok as Certo, Problema};
    let repos = &projeto.repositorios;
    let codigo = &repos.codigo;
    let integracao = |i: usize| prontidao.pronta().and_then(|p| p.integracoes.get(i));

    let item_codigo = if codigo.is_empty() {
        item(
            "codigo",
            Neutro,
            "Nenhum repositório de código",
            "Opcional: com o repositório, o app sabe de onde vem o código e qual branch usar.",
            "Adicionar",
            "codigo",
        )
    } else if *prontidao == Conferencia::Pendente {
        item(
            "codigo",
            Neutro,
            "Conferindo o acesso ao código…",
            plural(codigo.len(), "repositório", "repositórios"),
            "Ver repositórios",
            "codigo",
        )
    } else if *prontidao == Conferencia::Falhou {
        item(
            "codigo",
            Neutro,
            "Não foi possível conferir o acesso ao código",
            "Confira de novo na aba Código e demandas.",
            "Ver repositórios",
            "codigo",
        )
    } else {
        let com_falha: Vec<(&RepositorioCodigo, Option<&Integracao>, String)> = codigo
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let integ = integracao(i);
                primeira_falha(integ).map(|f| (c, integ, f))
            })
            .collect();
        // Token global do host ausente ou recusado pela API da forja: a pendência
        // leva a Acessos, mesmo que o repositório seja público (#215).
        let do_host = com_falha
            .iter()
            .find(|(c, integ, _)| c.token == OrigemToken::Global && sem_token_valido(*integ));
        let recusado_no_host = do_host
            .filter(|(_, integ, _)| passo_que_falhou(*integ).is_some_and(|p| p.id == "token"));
        if let Some((c, _, falha)) = recusado_no_host {
            ItemSaude {
                acessos: Some(true),
                ..item(
                    "codigo",
                    Problema,
                    format!("O token de {} foi recusado", c.host),
                    format!("{}: {falha}.", c.caminho),
                    "Abrir Acessos",
                    "codigo",
                )
            }
        } else if let Some((c, _, falha)) = com_falha.first() {
            ItemSaude {
                acessos: Some(do_host.is_some()),
                ..item(
                    "codigo",
                    Problema,
                    if com_falha.len() == 1 {
                        "Um repositório está sem acesso".to_string()
                    } else {
                        format!("{} repositórios estão sem acesso", com_falha.len())
                    },
                    format!("{}: {falha}.", c.caminho),
                    if do_host.is_some() {
                        "Abrir Acessos"
                    } else {
                        "Resolver"
                    },
                    "codigo",
                )
            }
        } else {
            item(
                "codigo",
                Certo,
                "Código acessível",
                format!(
                    "{} ao abrir.",
                    plural(
                        codigo.len(),
                        "repositório conferido",
                        "repositórios conferidos"
                    )
                ),
                "Ver repositórios",
                "codigo",
            )
        }
    };

    let integ_demandas = repos
        .tracker
        .as_ref()
        .and_then(|_| integracao(codigo.len()));
    let item_demandas = match &repos.tracker {
        None => item(
            "demandas",
            Neutro,
            "Demandas não conectadas",
            "Opcional: conecte o GitHub Issues, o GitLab Issues ou o Jira.",
            "Conectar",
            "codigo",
        ),
        Some(t) if falhou(integ_demandas) => {
            let pelo_host = demandas_com_token_do_host(t) && sem_token_valido(integ_demandas);
            ItemSaude {
                acessos: pelo_host.then_some(true),
                ..item(
                    "demandas",
                    Problema,
                    "As demandas não estão acessíveis",
                    format!(
                        "{}: {}.",
                        descrever_demandas(t),
                        primeira_falha(integ_demandas).unwrap_or_default()
                    ),
                    if pelo_host {
                        "Abrir Acessos"
                    } else {
                        "Resolver"
                    },
                    "codigo",
                )
            }
        }
        Some(t) => item(
            "demandas",
            if integ_demandas.is_some() {
                Certo
            } else {
                Neutro
            },
            if integ_demandas.is_some() {
                "Demandas conectadas"
            } else {
                "Conferindo as demandas…"
            },
            descrever_demandas(t),
            "Ver",
            "codigo",
        ),
    };

    // O destino da documentação só entra no checklist quando está cadastrado (#274).
    let item_docs = repos.docs.as_ref().map(|docs| {
        let integ = integracao(codigo.len() + usize::from(repos.tracker.is_some()));
        let texto = descrever_destino(docs, codigo);
        if falhou(integ) {
            let pelo_host = matches!(
                docs,
                DestinoDocs::Repositorio { repositorio, .. } if repositorio.token == OrigemToken::Global
            ) && sem_token_valido(integ);
            ItemSaude {
                acessos: pelo_host.then_some(true),
                ..item(
                    "docs",
                    Problema,
                    "O destino da documentação não está acessível",
                    format!("{texto}: {}.", primeira_falha(integ).unwrap_or_default()),
                    if pelo_host { "Abrir Acessos" } else { "Resolver" },
                    "codigo",
                )
            }
        } else {
            item(
                "docs",
                if integ.is_some() { Certo } else { Neutro },
                if integ.is_some() {
                    "Destino da documentação acessível"
                } else if *prontidao == Conferencia::Falhou {
                    "Não foi possível conferir o destino da documentação"
                } else {
                    "Conferindo o destino da documentação…"
                },
                texto,
                "Ver",
                "codigo",
            )
        }
    });

    let sumidas: Vec<_> = projeto.pastas.iter().filter(|p| !p.existe).collect();
    let item_leitura = match sumidas.first() {
        Some(p) => item(
            "leitura",
            Problema,
            if sumidas.len() == 1 {
                "Uma pasta não existe mais".to_string()
            } else {
                format!("{} pastas não existem mais", sumidas.len())
            },
            format!(
                "{}: remova-a ou aponte a pasta nova.",
                p.caminho.to_string_lossy()
            ),
            "Ajustar",
            "leitura",
        ),
        None => item(
            "leitura",
            Certo,
            "O que o agente lê",
            format!(
                "{}{}",
                plural(projeto.pastas.len(), "pasta", "pastas"),
                if projeto.exclusoes.is_empty() {
                    "; só as exclusões padrão (segredos, dependências, binários).".to_string()
                } else {
                    format!(
                        "; {}.",
                        plural(projeto.exclusoes.len(), "exclusão sua", "exclusões suas")
                    )
                }
            ),
            "Ajustar",
            "leitura",
        ),
    };

    let item_agente = match ambiente {
        Conferencia::Pendente => item(
            "agente",
            Neutro,
            "Verificando o agente…",
            "O app confere a configuração do Claude deste projeto.",
            "Ver",
            "agente",
        ),
        Conferencia::Falhou => item(
            "agente",
            Neutro,
            "Não foi possível verificar o agente",
            "Veja os detalhes na aba Agente.",
            "Ver",
            "agente",
        ),
        Conferencia::Pronta(true) => item(
            "agente",
            Certo,
            "Agente preparado",
            "Ferramentas do app conectadas ao Claude e avisos automáticos ligados.",
            "Ver",
            "agente",
        ),
        Conferencia::Pronta(false) => item(
            "agente",
            Problema,
            "Agente ainda não preparado",
            "Sem o preparo, o agente não consegue registrar afirmações no documento.",
            "Preparar",
            "agente",
        ),
    };

    let mut itens = vec![item_codigo, item_demandas];
    itens.extend(item_docs);
    itens.push(item_leitura);
    itens.push(item_agente);
    itens
}

/// O que a Saúde do cadastro confere de um projeto: o cadastro, o ambiente do
/// Claude e a prontidão das integrações (que vai à rede), como a tela faz ao
/// abrir.
#[derive(Debug, Clone)]
pub struct Conferido {
    pub projeto: ProjetoConfig,
    pub ambiente: Conferencia<bool>,
    pub prontidao: Conferencia<Prontidao>,
    /// Por que o ambiente ou a prontidão não puderam ser conferidos.
    pub erros: Vec<String>,
}

impl Conferido {
    pub fn itens(&self) -> Vec<ItemSaude> {
        itens_de_saude(&self.projeto, &self.ambiente, &self.prontidao)
    }
}

/// Confere o projeto como a tela faz ao abrir a Saúde do cadastro. Só falha se o
/// projeto não está cadastrado ou o cadastro está ilegível; o ambiente e a
/// prontidão que não puderem ser conferidos ficam como `Falhou`.
pub fn conferir(
    dados: &DiretorioDados,
    preparador: Option<&Preparador>,
    ferramentas: &Ferramentas,
    projeto: &str,
) -> Result<Conferido, String> {
    let projeto = crate::configuracoes::projeto_config(dados, projeto)?;
    let mut erros = Vec::new();
    let ambiente = match preparador {
        Some(p) => crate::analise::verificar_ambiente(dados, p, &projeto.id).map(|a| a.pronto),
        None => Err("a configuração do Claude Code não foi encontrada".to_string()),
    };
    if let Err(e) = &ambiente {
        erros.push(format!("ambiente do Claude: {e}"));
    }
    let prontidao = crate::repositorios::prontidao(dados, &projeto.id, ferramentas);
    if let Err(e) = &prontidao {
        erros.push(format!("integrações: {e}"));
    }
    Ok(Conferido {
        projeto,
        ambiente: ambiente.into(),
        prontidao: prontidao.into(),
        erros,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    /// Os mesmos casos do `saudeProjeto.test.ts`.
    const CASOS: &str = include_str!("../../src/saudeProjeto.casos.json");

    fn conferencia<T: serde::de::DeserializeOwned>(v: &Value) -> Conferencia<T> {
        match v.as_str() {
            Some("pendente") => Conferencia::Pendente,
            Some("falhou") => Conferencia::Falhou,
            _ => Conferencia::Pronta(serde_json::from_value(v.clone()).unwrap()),
        }
    }

    #[test]
    fn mesmos_itens_que_a_tela() {
        let casos: Vec<Value> = serde_json::from_str(CASOS).unwrap();
        assert!(casos.len() >= 6);
        for caso in casos {
            let nome = caso["nome"].as_str().unwrap();
            let projeto: ProjetoConfig = serde_json::from_value(caso["projeto"].clone())
                .unwrap_or_else(|e| panic!("{nome}: {e}"));
            let ambiente = match conferencia::<Value>(&caso["ambiente"]) {
                Conferencia::Pendente => Conferencia::Pendente,
                Conferencia::Falhou => Conferencia::Falhou,
                Conferencia::Pronta(a) => Conferencia::Pronta(a["pronto"].as_bool().unwrap()),
            };
            let prontidao = conferencia::<Prontidao>(&caso["prontidao"]);
            let itens = itens_de_saude(&projeto, &ambiente, &prontidao);
            let esperado: Vec<ItemSaude> =
                serde_json::from_value(caso["esperado"].clone()).unwrap();
            assert_eq!(itens, esperado, "caso {nome}");
            // A forma do JSON também é a da tela (`acessos` só quando há).
            assert_eq!(
                serde_json::to_value(&itens).unwrap(),
                caso["esperado"],
                "caso {nome}"
            );
        }
    }
}
