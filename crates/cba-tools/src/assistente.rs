//! Prompt do assistente de configuração (#498): a primeira mensagem do Claude Code
//! que o app abre, sem projeto, para configurar o app pelo `cba admin`.
//!
//! É um texto editável da base, no mesmo padrão dos prompts prontos
//! ([`crate::editavel`]): o padrão é embutido
//! (`crates/cba-tools/textos/prompts/assistente-configuracao.md`) e o arquivo
//! `<base>/_templates/prompts/assistente-configuracao.md`, quando existe, é usado
//! no lugar dele. No primeiro uso ainda não há base: vale o padrão.
//!
//! Diferente dos prompts prontos da análise, o texto mantém as quebras de linha: ele
//! vai como argumento do `claude` (prompt inicial), não digitado no terminal.
//!
//! As variáveis são [`VARIAVEIS`]: `{{contexto}}` (o motivo da abertura, montado a
//! partir de [`Motivo`]), `{{situacao}}` (o resumo do `cba admin app situacao`) e
//! `{{projeto}}` (o projeto em foco, ou "nenhum").

use cba_kb::{Base, CaminhoRelativo};
use serde::{Deserialize, Serialize};

use crate::editavel::{Aviso, Padrao};

/// Identificador do texto (nome do arquivo na base).
pub const ID: &str = "assistente-configuracao";

/// Rótulo do texto nas Configurações.
pub const ROTULO: &str = "Assistente de configuração";

/// Variáveis que o prompt do assistente aceita.
pub const VARIAVEIS: [&str; 3] = ["contexto", "situacao", "projeto"];

/// Sem estas, o pedido perde o sentido: o valor vai para o fim, com aviso.
pub const ESSENCIAIS: [&str; 2] = ["contexto", "situacao"];

/// Valor de `{{projeto}}` quando a abertura não é de um projeto.
pub const SEM_PROJETO: &str = "nenhum";

pub(crate) const PADRAO: Padrao = Padrao {
    pasta: crate::prompts::PASTA,
    nome: ID,
    texto: include_str!("../textos/prompts/assistente-configuracao.md"),
};

/// `_templates/prompts/assistente-configuracao.md`, relativo à raiz da base.
pub fn arquivo() -> CaminhoRelativo {
    PADRAO.arquivo()
}

/// Texto padrão embutido no app.
pub fn padrao() -> &'static str {
    PADRAO.texto
}

/// Descrição de cada variável, para o editor das Configurações.
pub fn descricao_da_variavel(nome: &str) -> &'static str {
    match nome {
        "contexto" => {
            "O motivo da abertura: primeira configuração, configuração geral ou o passo da \
             saúde do cadastro que falhou."
        }
        "situacao" => {
            "Resumo do `cba admin app situacao`: base, cliente de IA, projetos, conexões e \
             pendências."
        }
        "projeto" => "O projeto em foco (nome e identificador), ou \"nenhum\".",
        _ => "",
    }
}

/// Por que o assistente foi aberto: cada entrada da UI manda o seu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "motivo",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Motivo {
    /// "Configurar com o assistente" no primeiro uso.
    PrimeiroUso,
    /// O atalho do Início e o botão das Configurações.
    Geral,
    /// "Resolver com o assistente" num passo da Saúde do cadastro que falhou.
    Saude {
        /// Identificador do projeto cadastrado.
        projeto: String,
        /// Nome do projeto, quando a tela o conhece.
        #[serde(default)]
        nome: Option<String>,
        /// Título do passo que falhou.
        passo: String,
        /// O que a tela diz do problema.
        mensagem: String,
        /// O que a tela orienta fazer (rótulo da ação e aba).
        #[serde(default)]
        orientacao: Option<String>,
    },
}

/// Uma linha, sem quebras nem espaços repetidos: os textos da tela entram no
/// prompt sem desmontar o parágrafo.
fn linha(texto: &str) -> String {
    texto.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Motivo {
    /// O texto de `{{contexto}}`.
    pub fn contexto(&self) -> String {
        match self {
            Self::PrimeiroUso => "primeira configuração do app: escolher o cliente de IA e a \
                pasta da base de conhecimento, cadastrar o primeiro projeto e deixar a saúde \
                do cadastro dele toda verde, sem eu precisar abrir outras telas (exceto para \
                informar credenciais)."
                .into(),
            Self::Geral => "configuração geral do app: revisar a situação e ajustar o que eu \
                pedir em conexões, projetos, base de conhecimento e acessos."
                .into(),
            Self::Saude {
                passo,
                mensagem,
                orientacao,
                ..
            } => {
                let mut t = format!(
                    "resolver um problema na saúde do cadastro do projeto em foco. Passo que \
                     falhou: {}. Mensagem da tela: {}.",
                    linha(passo).trim_end_matches('.'),
                    linha(mensagem).trim_end_matches('.')
                );
                if let Some(o) = orientacao.as_deref().map(linha).filter(|o| !o.is_empty()) {
                    t.push_str(&format!(
                        " Orientação da tela: {}.",
                        o.trim_end_matches('.')
                    ));
                }
                t.push_str(" Confira com `cba admin projeto saude` antes e depois.");
                t
            }
        }
    }

    /// O texto de `{{projeto}}`.
    pub fn projeto(&self) -> String {
        match self {
            Self::Saude { projeto, nome, .. } => match nome.as_deref().map(linha) {
                Some(n) if !n.is_empty() && n != *projeto => format!("{n} ({})", linha(projeto)),
                _ => linha(projeto),
            },
            _ => SEM_PROJETO.into(),
        }
    }
}

/// O prompt do assistente com as variáveis preenchidas. `base` é a base de
/// conhecimento, quando já existe (o texto editado nela vale no lugar do padrão);
/// `situacao` é o resumo do `cba admin app situacao`. Os avisos (arquivo ilegível,
/// variável desconhecida ou ausente) não impedem o uso.
pub fn prompt(base: Option<&Base>, motivo: &Motivo, situacao: &str) -> (String, Vec<Aviso>) {
    let (texto, aviso) = match base {
        Some(b) => PADRAO.da_base(b),
        None => (PADRAO.embutido(), None),
    };
    let contexto = motivo.contexto();
    let projeto = motivo.projeto();
    let situacao = situacao.trim().to_owned();
    let valor = |nome: &str| -> Option<String> {
        Some(match nome {
            "contexto" => contexto.clone(),
            "situacao" => situacao.clone(),
            "projeto" => projeto.clone(),
            _ => return None,
        })
    };
    let (preenchido, mut avisos) = texto.preencher(valor, &ESSENCIAIS, |nome, v| match nome {
        "contexto" => format!("\n\nMotivo desta conversa: {v}"),
        _ => format!("\n\nSituação atual do app:\n\n{v}"),
    });
    avisos.splice(0..0, aviso);
    (preenchido.trim().to_owned(), avisos)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SITUACAO: &str = "Base de conhecimento: não escolhida\nPronto: não (2 pendências)";

    #[test]
    fn padrao_sem_avisos_com_tudo_preenchido() {
        let (t, avisos) = prompt(None, &Motivo::PrimeiroUso, SITUACAO);
        assert!(avisos.is_empty(), "{avisos:?}");
        assert!(!t.contains("{{"), "{t}");
        assert!(!t.contains("<!--"), "{t}");
        assert!(t.contains("primeira configuração do app"), "{t}");
        assert!(t.contains("Projeto em foco: nenhum"), "{t}");
        // A situação mantém as linhas.
        assert!(
            t.contains("Base de conhecimento: não escolhida\nPronto: não"),
            "{t}"
        );
    }

    #[test]
    fn saude_leva_projeto_passo_mensagem_e_orientacao() {
        let motivo = Motivo::Saude {
            projeto: "faturamento-exemplo".into(),
            nome: Some("Faturamento Exemplo".into()),
            passo: "Código".into(),
            mensagem: "O repositório\nnão foi clonado.".into(),
            orientacao: Some("Abrir Código e repositórios".into()),
        };
        let (t, _) = prompt(None, &motivo, SITUACAO);
        assert!(
            t.contains("Projeto em foco: Faturamento Exemplo (faturamento-exemplo)"),
            "{t}"
        );
        assert!(
            t.contains(
                "Passo que falhou: Código. Mensagem da tela: O repositório não foi clonado. \
                 Orientação da tela: Abrir Código e repositórios."
            ),
            "{t}"
        );
    }

    #[test]
    fn texto_da_base_vale_e_essenciais_ausentes_vao_para_o_fim() {
        let dir = tempfile::tempdir().unwrap();
        let base = Base::criar(dir.path()).unwrap();
        base.gravar_texto(&arquivo(), "<!-- da casa -->\nOlá {{projeto}}. {{x}}\n")
            .unwrap();
        let (t, avisos) = prompt(Some(&base), &Motivo::Geral, SITUACAO);
        assert!(t.starts_with("Olá nenhum. {{x}}"), "{t}");
        assert!(
            t.contains("Motivo desta conversa: configuração geral"),
            "{t}"
        );
        assert!(
            t.contains("Situação atual do app:\n\nBase de conhecimento"),
            "{t}"
        );
        let mensagens: Vec<String> = avisos.iter().map(ToString::to_string).collect();
        assert_eq!(
            mensagens,
            [
                "_templates/prompts/assistente-configuracao.md, linha 2: variável desconhecida `{{x}}`",
                "_templates/prompts/assistente-configuracao.md não usa a variável `{{contexto}}`; o valor foi para o fim",
                "_templates/prompts/assistente-configuracao.md não usa a variável `{{situacao}}`; o valor foi para o fim",
            ]
        );
    }

    #[test]
    fn base_sem_o_arquivo_usa_o_padrao() {
        let dir = tempfile::tempdir().unwrap();
        let base = Base::criar(dir.path()).unwrap();
        assert_eq!(
            prompt(Some(&base), &Motivo::Geral, SITUACAO),
            prompt(None, &Motivo::Geral, SITUACAO)
        );
    }

    #[test]
    fn motivo_em_json() {
        let m: Motivo = serde_json::from_str(r#"{"motivo":"primeiroUso"}"#).unwrap();
        assert_eq!(m, Motivo::PrimeiroUso);
        let m: Motivo = serde_json::from_str(
            r#"{"motivo":"saude","projeto":"p","passo":"Código","mensagem":"m"}"#,
        )
        .unwrap();
        assert_eq!(m.projeto(), "p");
    }
}
