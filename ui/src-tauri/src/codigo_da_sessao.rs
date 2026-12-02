//! Atualização do código ao iniciar a sessão do agente numa análise nova (#434).
//!
//! A tela da análise chama [`atualizar_codigo_sessao_app`] antes de abrir a
//! primeira conversa de uma análise recém-criada (nunca numa retomada). Aqui se
//! decide se a atualização roda:
//!
//! - **preferência do projeto** desligada (`atualizar_codigo`): nada acontece;
//! - **outra sessão ativa no mesmo código** ([`outra_sessao_ativa`]): nada de
//!   rede, e cada repositório sai como `outra-sessao`, com o commit em uso;
//! - senão, [`cba_tools::codigo_da_sessao::atualizar`] atualiza todos os
//!   repositórios em paralelo, com [`PRAZO_SESSAO`] de rede para cada um.
//!
//! O resultado fica na análise ([`cba_core::codigo_da_sessao`]). Quando algum
//! commit mudou, o inventário e o mapa estrutural do código são refeitos e as
//! evidências revalidadas numa thread, sem segurar a sessão.
//!
//! "Pular" ([`pular_atualizacao_codigo_app`]) marca a atualização em curso do
//! projeto: a tela segue na hora, e o backend não mexe na pasta depois disso.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use cba_core::analise::EstadoSessao;
use cba_core::dados::DiretorioDados;
use cba_core::eventos::Mudanca;
use cba_core::tempo::agora_ms;
use cba_index::{Cadastro, Projeto};
use cba_kb::Id;
use cba_repos::atualizacao::{CodigoNaSessao, PRAZO_SESSAO, SituacaoCodigo};
use cba_repos::demanda::Ferramentas;
use cba_session::sessoes::{RegistroSessao, Sessoes};
use cba_tools::codigo_da_sessao as codigo;
use serde::Serialize;

/// Sessão sem notícia há mais que isto não segura a atualização (caiu sem
/// `SessionEnd`).
pub const VALIDADE_DA_SESSAO: Duration = Duration::from_secs(24 * 3600);

/// Resultado para a tela.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultadoAtualizacao {
    /// A preferência do projeto está desligada: nada foi feito.
    pub desligado: bool,
    /// Um por repositório de código, na ordem do cadastro.
    pub repositorios: Vec<CodigoNaSessao>,
    /// Algum commit mudou.
    pub mudou: bool,
    /// O inventário, o mapa e a revalidação rodam em segundo plano.
    pub indice_em_segundo_plano: bool,
}

/// Marcas de "pular" das atualizações em curso, por projeto.
fn em_curso() -> &'static Mutex<HashMap<String, Arc<AtomicBool>>> {
    static EM_CURSO: OnceLock<Mutex<HashMap<String, Arc<AtomicBool>>>> = OnceLock::new();
    EM_CURSO.get_or_init(Default::default)
}

fn canonica(p: &Path) -> PathBuf {
    dunce::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

/// As pastas de código de um projeto: as do cadastro e as dos clones.
fn pastas_de_codigo(projeto: &Projeto) -> Vec<PathBuf> {
    let mut pastas: Vec<PathBuf> = projeto
        .pastas
        .iter()
        .map(|p| canonica(&p.caminho))
        .collect();
    pastas.extend(
        codigo::clones(projeto)
            .into_iter()
            .map(|(_, p)| canonica(&p)),
    );
    pastas
}

fn se_cruzam(a: &[PathBuf], b: &[PathBuf]) -> bool {
    a.iter()
        .any(|x| b.iter().any(|y| x.starts_with(y) || y.starts_with(x)))
}

/// Há sessão viva (ativa ou aguardando o analista, com notícia nas últimas
/// [`VALIDADE_DA_SESSAO`]) no mesmo projeto ou noutro projeto cujas pastas de
/// código cruzam as deste. `outro` lê o cadastro de outro projeto.
pub fn outra_sessao_ativa(
    projeto: &Projeto,
    registros: &[RegistroSessao],
    agora_ms: u64,
    outro: impl Fn(&str) -> Option<Projeto>,
) -> bool {
    let validade = VALIDADE_DA_SESSAO.as_millis() as u64;
    let nossas = pastas_de_codigo(projeto);
    registros
        .iter()
        .filter(|r| {
            matches!(
                r.estado,
                EstadoSessao::Ativa | EstadoSessao::AguardandoAnalista
            )
        })
        .filter(|r| agora_ms.saturating_sub(r.atualizada_ms) <= validade)
        .any(|r| {
            r.projeto == projeto.id
                || outro(&r.projeto).is_some_and(|p| se_cruzam(&nossas, &pastas_de_codigo(&p)))
        })
}

/// Atualiza (ou não) o código do projeto e grava o resultado na análise.
pub fn atualizar_codigo(
    dados: &DiretorioDados,
    projeto: &str,
    analise: Option<&str>,
    f: &Ferramentas,
    prazo: Duration,
    pular: &AtomicBool,
) -> Result<ResultadoAtualizacao, String> {
    let cadastro = Cadastro::em(dados.projetos());
    let p = cadastro
        .obter(projeto)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("o projeto \"{projeto}\" não está cadastrado"))?;
    if !p.atualizar_codigo {
        return Ok(ResultadoAtualizacao {
            desligado: true,
            repositorios: Vec::new(),
            mudou: false,
            indice_em_segundo_plano: false,
        });
    }
    let registros = Sessoes::do_diretorio(dados).listar().unwrap_or_else(|e| {
        tracing::warn!(erro = %e, "sessões ilegíveis: segue como se não houvesse outra");
        Vec::new()
    });
    let ocupado = outra_sessao_ativa(&p, &registros, agora_ms(), |id| {
        cadastro.obter(id).ok().flatten()
    });
    let repositorios = if ocupado {
        codigo::sem_atualizar(&p, f, SituacaoCodigo::OutraSessao)
    } else {
        codigo::atualizar(&p, f, prazo, pular)
    };
    let mudou = codigo::mudou(&repositorios);
    for r in &repositorios {
        // Sem pasta nem detalhe: só o repositório e a situação.
        tracing::info!(
            repositorio = %r.repositorio,
            situacao = ?r.situacao,
            commits_novos = r.commits_novos,
            "código ao iniciar a sessão"
        );
    }
    if let Some(analise) = analise
        && !repositorios.is_empty()
    {
        let id = Id::analisar(analise.trim()).map_err(|e| e.to_string())?;
        let registro = codigo::registro(&repositorios, agora_ms());
        let amb = crate::analise::ambiente(dados, projeto)?;
        if let Err(e) = amb.analises.alterar(&id, Mudanca::Sessao, |a, _| {
            a.registrar_codigo_da_sessao(registro);
            Ok(())
        }) {
            tracing::warn!(erro = %e, "código da sessão não registrado na análise");
        }
    }
    Ok(ResultadoAtualizacao {
        desligado: false,
        repositorios,
        mudou,
        indice_em_segundo_plano: mudou,
    })
}

/// Com o commit novo: inventário e mapa estrutural do código e, em seguida, a
/// revalidação das evidências (regras e análises), sem bloquear a sessão.
fn reindexar_em_segundo_plano(dados: DiretorioDados, projeto: String) {
    let r = std::thread::Builder::new()
        .name("cba-codigo-atualizado".into())
        .spawn(move || {
            if let Err(e) = Cadastro::em(dados.projetos()).mapear(&projeto) {
                tracing::warn!(erro = %e, "mapa do código não refeito depois da atualização");
            }
            match crate::projeto::revalidar(&dados, &projeto) {
                Ok(r) => tracing::info!(
                    evidencias = r.evidencias,
                    desatualizadas = r.desatualizadas,
                    "evidências revalidadas depois da atualização do código"
                ),
                Err(e) => tracing::warn!(erro = %e, "revalidação depois da atualização falhou"),
            }
        });
    if let Err(e) = r {
        tracing::warn!(erro = %e, "não foi possível reindexar o código em segundo plano");
    }
}

fn dados() -> Result<DiretorioDados, String> {
    DiretorioDados::padrao().map_err(|e| format!("diretório de dados do app inacessível: {e}"))
}

#[tauri::command]
pub async fn atualizar_codigo_sessao_app(
    projeto: String,
    analise: Option<String>,
) -> Result<ResultadoAtualizacao, String> {
    let dados = dados()?;
    let pular = Arc::new(AtomicBool::new(false));
    if let Ok(mut m) = em_curso().lock() {
        m.insert(projeto.clone(), Arc::clone(&pular));
    }
    let chave = projeto.clone();
    let marca = Arc::clone(&pular);
    let resultado = tauri::async_runtime::spawn_blocking(move || {
        let r = atualizar_codigo(
            &dados,
            &projeto,
            analise.as_deref(),
            &Ferramentas::default(),
            PRAZO_SESSAO,
            &marca,
        );
        if let Ok(r) = &r
            && r.mudou
        {
            reindexar_em_segundo_plano(dados, projeto);
        }
        r
    })
    .await
    .map_err(|e| format!("falha interna: {e}"))?;
    if let Ok(mut m) = em_curso().lock()
        && m.get(&chave).is_some_and(|a| Arc::ptr_eq(a, &pular))
    {
        m.remove(&chave);
    }
    resultado
}

/// O analista pulou: a atualização em curso do projeto não mexe mais na pasta.
#[tauri::command]
pub fn pular_atualizacao_codigo_app(projeto: String) {
    if let Ok(m) = em_curso().lock()
        && let Some(a) = m.get(&projeto)
    {
        a.store(true, Ordering::SeqCst);
    }
}

#[cfg(test)]
#[path = "codigo_da_sessao_testes.rs"]
mod tests;
