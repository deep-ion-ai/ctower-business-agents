//! Grupo `base` do `cba admin` (#496): a pasta da base de conhecimento, como o
//! primeiro uso e Configurações › Base fazem.
//!
//! As ações chamam as mesmas funções que os comandos Tauri chamam: avaliação e
//! escolha da pasta ([`crate::primeiro_uso`]), dados da base, troca (mover ou
//! reapontar) e reconstrução do índice ([`crate::configuracoes`]). A troca pausa
//! as vigias da base, inclusive a do app aberto, e o app religa a vigia na base
//! nova ([`crate::base::travar_troca`]).

use std::path::PathBuf;

use serde::Serialize;
use serde_json::json;

use super::app::arg_caminho;
use super::registro::{Acao, Argumento, Contexto, Credencial, Entrada, Grupo, Opcao};
use super::saida::{ErroAdmin, Resultado, Saida};
use crate::configuracoes::{self, AvaliacaoTroca, InfoBase, ModoTroca};
use crate::primeiro_uso::{self, AvaliacaoBase, EstadoPasta, Restricoes, canonica_aproximada};
use cba_core::config::Config;
use cba_core::dados::DiretorioDados;

const PASTA: Argumento = Argumento {
    nome: "pasta",
    descricao: "caminho completo da pasta",
    obrigatorio: true,
};

pub const GRUPO: Grupo = Grupo {
    nome: "base",
    descricao: "pasta da base de conhecimento: escolha, troca e índice",
    acoes: &[
        Acao {
            nome: "mostrar",
            descricao: "Mostra a pasta da base, quantos arquivos e quanto ocupa, se é um \
                        repositório git e quando o índice foi atualizado.",
            retorno: "caminho, existe, arquivos, bytes, git, indiceAtualizadoEm (segundos desde \
                      1970 ou null)",
            argumentos: &[],
            opcoes: &[],
            destrutiva: false,
            simulavel: false,
            credencial: Credencial::Nenhuma,
            executar: mostrar,
        },
        Acao {
            nome: "configurar",
            descricao: "Escolhe a pasta da base no primeiro uso: confere, cria (ou completa) e \
                        grava na configuração. Recusa pasta temporária, o diretório de dados \
                        do app e as pastas (e os repositórios) dos projetos. Com outra base já \
                        escolhida, use base trocar. --simular mostra a conferência sem criar \
                        nada.",
            retorno: "caminho, estado (nova, vazia, base, comArquivos), recusa (null se pode), \
                      git; e configurada (false com --simular)",
            argumentos: &[PASTA],
            opcoes: &[],
            destrutiva: false,
            simulavel: true,
            credencial: Credencial::Nenhuma,
            executar: configurar,
        },
        Acao {
            nome: "trocar",
            descricao: "Troca a pasta da base, como Configurações › Base. mover: copia a base \
                        para uma pasta nova ou vazia, confere cada arquivo, passa a usar a \
                        nova e apaga a antiga. reapontar: passa a usar a outra pasta; os \
                        documentos da atual ficam lá. O índice é reconstruído, e as vigias da \
                        base (inclusive a do app aberto) param durante a troca e religam na \
                        base nova. --simular mostra a conferência sem trocar.",
            retorno: "modo, base, anterior, copiados, origemApagada, indexados, avisos; com \
                      --simular: a conferência (destino, atual, arquivos, bytes, recusaMover, \
                      recusaReapontar, sessoesAbertas) e recusa (a do modo pedido)",
            argumentos: &[PASTA],
            opcoes: &[Opcao::valor("modo", "MODO", true, "mover ou reapontar")],
            destrutiva: true,
            simulavel: true,
            credencial: Credencial::Nenhuma,
            executar: trocar,
        },
        Acao {
            nome: "reindexar",
            descricao: "Reconstrói o índice de busca a partir da base inteira.",
            retorno: "base, indexados (documentos no índice)",
            argumentos: &[],
            opcoes: &[],
            destrutiva: false,
            simulavel: false,
            credencial: Credencial::Nenhuma,
            executar: reindexar,
        },
    ],
};

fn mostrar(ctx: &Contexto, _: &Entrada) -> Resultado {
    mostrar_base(&ctx.dados)
}

fn configurar(ctx: &Contexto, e: &Entrada) -> Resultado {
    configurar_base(&ctx.dados, &Restricoes::padrao(), e)
}

fn trocar(ctx: &Contexto, e: &Entrada) -> Resultado {
    trocar_base(&ctx.dados, &Restricoes::padrao(), e)
}

fn reindexar(ctx: &Contexto, _: &Entrada) -> Resultado {
    reindexar_base(&ctx.dados)
}

// ------------------------------------------------------------ apoio

/// Erro de uma função comum (texto), no código certo.
fn da_funcao(msg: String) -> ErroAdmin {
    if msg.contains("ilegív")
        || msg.contains("inacessív")
        || msg.starts_with("não foi possível")
        || msg.contains("índice:")
    {
        ErroAdmin::falha_externa(msg)
    } else {
        ErroAdmin::validacao(msg)
    }
}

fn sem_base() -> ErroAdmin {
    ErroAdmin::nao_encontrado(
        "a pasta da base de conhecimento ainda não foi escolhida. Use: cba admin base \
         configurar <pasta>",
    )
}

fn base_atual(dados: &DiretorioDados) -> Result<Option<PathBuf>, ErroAdmin> {
    Config::ler(dados)
        .map(|c| c.base)
        .map_err(|e| ErroAdmin::falha_externa(format!("configuração do app ilegível: {e}")))
}

/// “1,2 MB”, como a tela.
fn tamanho(bytes: u64) -> String {
    const UNIDADES: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} bytes");
    }
    let mut v = bytes as f64 / 1024.0;
    let mut u = 0;
    while v >= 1024.0 && u < UNIDADES.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    format!("{v:.1} {}", UNIDADES[u]).replace('.', ",")
}

fn plural(n: usize, um: &str, varios: &str) -> String {
    format!("{n} {}", if n == 1 { um } else { varios })
}

fn descrever_estado(e: Option<EstadoPasta>) -> &'static str {
    match e {
        Some(EstadoPasta::Nova) => "ainda não existe; será criada",
        Some(EstadoPasta::Vazia) => "existe e está vazia",
        Some(EstadoPasta::Base) => "já é uma base",
        Some(EstadoPasta::ComArquivos) => "tem outros arquivos; a base fica junto deles",
        None => "não é uma pasta",
    }
}

fn aviso_sessoes(n: usize) -> Option<String> {
    (n > 0).then(|| {
        format!(
            "Há {} com o Claude que podem estar abertas. Feche as conversas antes de trocar a \
             base, para nada ser gravado na pasta antiga",
            plural(n, "conversa", "conversas")
        )
    })
}

// ------------------------------------------------------------ ações

pub(super) fn mostrar_base(dados: &DiretorioDados) -> Resultado {
    let info: InfoBase = configuracoes::info_base(dados)
        .map_err(da_funcao)?
        .ok_or_else(sem_base)?;
    let mut texto = format!("Base de conhecimento: {}\n", info.caminho.display());
    if info.existe {
        texto.push_str(&format!(
            "{} ({})\nRepositório git: {}\n",
            plural(info.arquivos, "arquivo", "arquivos"),
            tamanho(info.bytes),
            if info.git { "sim" } else { "não" }
        ));
    } else {
        texto.push_str("A pasta não existe mais.\n");
    }
    texto.push_str(&match info.indice_atualizado_em {
        Some(s) => format!(
            "Índice atualizado em: {}",
            cba_core::tempo::instante_iso(s.saturating_mul(1000))
        ),
        None => "Índice: ainda não criado".into(),
    });
    let mut saida = Saida::nova(&info, texto);
    if !info.existe {
        saida = saida.com_aviso(format!(
            "a pasta da base não existe. Recrie com: cba admin base configurar {}",
            arg_caminho(&info.caminho)
        ));
    }
    Ok(saida)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct BaseConfigurada {
    #[serde(flatten)]
    avaliacao: AvaliacaoBase,
    configurada: bool,
}

pub(super) fn configurar_base(
    dados: &DiretorioDados,
    restricoes: &Restricoes,
    e: &Entrada,
) -> Resultado {
    let pasta = e.argumento("pasta").unwrap_or_default();
    let avaliacao = primeiro_uso::avaliar_base(dados, restricoes, pasta).map_err(da_funcao)?;
    let atual = base_atual(dados)?;
    let outra = atual
        .as_deref()
        .filter(|a| canonica_aproximada(a) != avaliacao.caminho);
    let estado = descrever_estado(avaliacao.estado);
    if e.simular() {
        let mut texto = format!("Pasta: {} ({estado})\n", avaliacao.caminho.display());
        texto.push_str(&match (&avaliacao.recusa, outra) {
            (Some(r), _) => format!("Recusada: {r}."),
            (None, Some(a)) => format!(
                "Já há outra base escolhida ({}): para trocar, use cba admin base trocar.",
                a.display()
            ),
            (None, None) => "Pode ser usada. Nada foi gravado (--simular).".into(),
        });
        return Ok(Saida::nova(
            BaseConfigurada {
                avaliacao,
                configurada: false,
            },
            texto,
        ));
    }
    if let Some(r) = &avaliacao.recusa {
        return Err(
            ErroAdmin::validacao(format!("{}: {r}", avaliacao.caminho.display()))
                .com_detalhes(&avaliacao),
        );
    }
    if let Some(a) = outra {
        return Err(ErroAdmin::conflito(format!(
            "já há outra base escolhida ({}). Para trocar de pasta (movendo os documentos ou \
             não), use: cba admin base trocar {} --modo mover|reapontar",
            a.display(),
            arg_caminho(&avaliacao.caminho)
        )));
    }
    let gravada = primeiro_uso::configurar_base(dados, restricoes, pasta).map_err(da_funcao)?;
    Ok(Saida::nova(
        BaseConfigurada {
            avaliacao: AvaliacaoBase {
                caminho: gravada.clone(),
                ..avaliacao
            },
            configurada: true,
        },
        format!("Base de conhecimento: {} ({estado}).", gravada.display()),
    ))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct TrocaSimulada {
    #[serde(flatten)]
    avaliacao: AvaliacaoTroca,
    modo: ModoTroca,
    recusa: Option<String>,
}

pub(super) fn trocar_base(
    dados: &DiretorioDados,
    restricoes: &Restricoes,
    e: &Entrada,
) -> Resultado {
    let pasta = e.argumento("pasta").unwrap_or_default();
    let modo = match e.valor("modo").map(|m| m.trim().to_lowercase()).as_deref() {
        Some("mover") => ModoTroca::Mover,
        Some("reapontar") => ModoTroca::Reapontar,
        outro => {
            return Err(ErroAdmin::uso(format!(
                "--modo espera mover ou reapontar, recebeu \"{}\". Veja: cba admin base trocar \
                 --help",
                outro.unwrap_or_default()
            )));
        }
    };
    let avaliacao = configuracoes::avaliar_troca(dados, restricoes, pasta).map_err(da_funcao)?;
    let recusa = match modo {
        ModoTroca::Mover => avaliacao.recusa_mover.clone(),
        ModoTroca::Reapontar => avaliacao.recusa_reapontar.clone(),
    };
    let aviso = aviso_sessoes(avaliacao.sessoes_abertas);
    let destino = avaliacao.destino.caminho.clone();
    let origem = avaliacao
        .atual
        .as_deref()
        .map_or_else(|| "(nenhuma)".into(), |a| a.display().to_string());
    let conteudo = format!(
        "{} ({})",
        plural(avaliacao.arquivos, "arquivo", "arquivos"),
        tamanho(avaliacao.bytes)
    );
    if e.simular() {
        let mut texto = format!(
            "Base atual: {origem} — {conteudo}\nPasta nova: {} ({})\n",
            destino.display(),
            descrever_estado(avaliacao.destino.estado)
        );
        for (nome, r) in [
            ("Mover", &avaliacao.recusa_mover),
            ("Reapontar", &avaliacao.recusa_reapontar),
        ] {
            texto.push_str(&match r {
                Some(r) => format!("{nome}: recusado ({r})\n"),
                None => format!("{nome}: possível\n"),
            });
        }
        texto.push_str("Nada foi gravado (--simular).");
        let mut saida = Saida::nova(
            TrocaSimulada {
                avaliacao,
                modo,
                recusa,
            },
            texto,
        );
        saida.avisos.extend(aviso);
        return Ok(saida);
    }
    if let Some(r) = recusa {
        let modo_nome = if modo == ModoTroca::Mover {
            "mover"
        } else {
            "reapontar"
        };
        return Err(
            ErroAdmin::validacao(format!("não dá para {modo_nome} a base: {r}"))
                .com_detalhes(&avaliacao),
        );
    }
    let o_que_faria = match modo {
        ModoTroca::Mover => format!(
            "Moveria a base de {origem} — {conteudo} — para {}: copia, confere cada arquivo, \
             passa a usar a pasta nova, reconstrói o índice e apaga a pasta antiga",
            destino.display()
        ),
        ModoTroca::Reapontar => format!(
            "Passaria a usar {} como base e reconstruiria o índice; os documentos de {origem} \
             ficam lá, intactos, e deixam de aparecer no app",
            destino.display()
        ),
    };
    let o_que_faria = match &aviso {
        Some(a) => format!("{o_que_faria}. Atenção: {a}"),
        None => o_que_faria,
    };
    e.exigir_confirmacao(&o_que_faria)?;
    let feito = configuracoes::trocar_base(dados, restricoes, pasta, modo).map_err(da_funcao)?;
    let mut texto = match modo {
        ModoTroca::Mover => format!(
            "Base movida para {}: {} copiados e conferidos{}.",
            feito.base.display(),
            plural(feito.copiados, "arquivo", "arquivos"),
            if feito.origem_apagada {
                "; a pasta antiga foi apagada"
            } else {
                ""
            }
        ),
        ModoTroca::Reapontar => format!("O app passou a usar {}.", feito.base.display()),
    };
    if let Some(n) = feito.indexados {
        texto.push_str(&format!(
            " Índice reconstruído com {}.",
            plural(n, "documento", "documentos")
        ));
    }
    let mut saida = Saida::nova(&feito, texto);
    saida.avisos.extend(aviso);
    saida.avisos.extend(feito.avisos.iter().cloned());
    Ok(saida)
}

pub(super) fn reindexar_base(dados: &DiretorioDados) -> Resultado {
    let base = base_atual(dados)?.ok_or_else(sem_base)?;
    if !base.is_dir() {
        return Err(ErroAdmin::nao_encontrado(format!(
            "a pasta da base ({}) não existe. Recrie com: cba admin base configurar {}",
            base.display(),
            arg_caminho(&base)
        )));
    }
    let n = configuracoes::reconstruir_indice(dados, &base).map_err(ErroAdmin::falha_externa)?;
    Ok(Saida::nova(
        json!({ "base": base, "indexados": n }),
        format!(
            "Índice reconstruído com {}.",
            plural(n, "documento", "documentos")
        ),
    ))
}
