//! Modelo da análise: análise, sessão, afirmação, evidência, pergunta, sugestão e
//! termo proposto, cada um com o seu estado (spec, seções 4, 6.5 e 11).
//!
//! Este módulo é só domínio: tipos, invariantes e transições de estado, sem disco.
//! A persistência (um arquivo de estado por análise, na base) e a notificação ao app
//! estão em [`crate::analises`].
//!
//! # Estados
//!
//! ```text
//! Análise:   criada ──► em-andamento ◄──► concluida ──► aprovada
//!                 (registro ou sessão)  (concluir / registro novo)
//! Sessão:    ativa ◄──► aguardando-analista ──► concluida ──► encerrada
//!            (qualquer estado volta a ativa, menos encerrada)
//! Afirmação: registrada ──► confirmada | incorreta | aprofundar ; qualquer ◄──► a-revalidar
//! Evidência: valida ◄──► a-revalidar (o hash do trecho não confere mais / voltou a conferir)
//! Critério, cenário, tabela: valido ◄──► a-revalidar (evidência citada; ao lado da decisão)
//! Pergunta:  aberta ──► respondida | descartada
//! Sugestão:  proposta ──► aceita | recusada
//! Termo:     proposto ──► aceito | recusado
//! ```
//!
//! Itens de uma análise (afirmações, perguntas, sugestões, termos) têm número sequencial a
//! partir de 1, único dentro da análise e nunca reaproveitado.

use cba_kb::frontmatter::{Linhas, StatusAnalise, StatusSugestao, TipoDocumento};
use cba_kb::informada::{Destinatario, Informacao};
use cba_kb::{CaminhoRelativo, Id, IdCenario, IdFuncionalidade, IdHistoria, IdReuniao};
use serde::{Deserialize, Serialize};

use crate::cenarios::{Cenario, TabelaDecisao};
use crate::codigo_da_sessao::CodigoDaSessao;
use crate::conducao::{Conducao, Contestacao, ExecucaoWorkflow};
use crate::consultas::{BancoLigado, ConsultaDados, EvidenciaDados};
use crate::diagramas::Diagrama;
use crate::historias::Historia;
use crate::manual::PassoManual;
use crate::parecer::{
    Achado, AvaliacaoInvest, EstadoAchado, NovoAchado, Parecer, Veredito, VereditoRegistrado,
};
use crate::prototipo::Prototipo;
use crate::requisito::{Fundamento, ItemRequisito, Revalidacao};
use crate::verificacoes::VerificacaoDados;

/// Versão do formato do arquivo de estado. Sobe quando um campo muda de sentido;
/// campos novos com valor padrão não exigem mudança.
pub const VERSAO_DO_FORMATO: u32 = 1;

/// Fluxo da análise (spec, seções 4.3 a 4.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fluxo {
    /// Pergunta ao sistema.
    Perguntar,
    /// Explicação de funcionalidade (documento negocial).
    Explicar,
    /// Análise de impacto de uma demanda.
    Impacto,
    /// Análise de uma reunião a partir do transcript: o agente monta a ata
    /// (épico #93).
    Reuniao,
    /// Revisão de qualidade de um requisito ou história contra a base e o código:
    /// o agente monta o parecer de revisão (#116).
    Revisar,
    /// Histórias de usuário com critérios de aceite, a partir de uma análise de
    /// origem ou de uma demanda (#115). As histórias ficam em
    /// [`Analise::historias`] ([`crate::historias`]).
    Historias,
    /// Cenários de teste derivados das regras, a partir de uma análise de origem
    /// (do código ou de histórias), de uma demanda ou só das regras citadas (#117).
    /// As tabelas de decisão e os cenários ficam em [`Analise::tabelas`] e
    /// [`Analise::cenarios`] ([`crate::cenarios`]).
    Cenarios,
    /// Manual do usuário de uma funcionalidade do mapa, com o passo a passo e os
    /// prints de tela (#272). Os passos ficam em [`Analise::passos`]
    /// ([`crate::manual`]).
    Manual,
    /// Protótipo de telas a partir de uma análise de origem validada (#381): as
    /// telas afetadas, novas ou alteradas, com os elementos ligados às regras e
    /// aos critérios de aceite da origem. Ficam em [`Analise::prototipo`]
    /// ([`crate::prototipo`]).
    Prototipo,
}

impl Fluxo {
    /// Tipo do documento que o fluxo produz.
    pub fn tipo_documento(self) -> TipoDocumento {
        match self {
            Self::Perguntar => TipoDocumento::Pergunta,
            Self::Explicar => TipoDocumento::Funcionalidade,
            Self::Impacto => TipoDocumento::AnaliseImpacto,
            Self::Reuniao => TipoDocumento::AnaliseReuniao,
            Self::Revisar => TipoDocumento::ParecerRevisao,
            Self::Historias => TipoDocumento::Historias,
            Self::Cenarios => TipoDocumento::CenariosTeste,
            Self::Manual => TipoDocumento::Manual,
            Self::Prototipo => TipoDocumento::Prototipo,
        }
    }
}

/// Estado da análise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EstadoAnalise {
    /// Criada pelo app, ainda sem sessão nem registro.
    Criada,
    /// Um agente está trabalhando (houve sessão ou registro).
    EmAndamento,
    /// A rodada foi concluída (`concluir_analise`); aguarda a revisão do analista.
    Concluida,
    /// Aprovada pelo analista. Não aceita registros novos.
    Aprovada,
}

impl EstadoAnalise {
    /// `status` do frontmatter do documento.
    pub fn status_documento(self) -> StatusAnalise {
        match self {
            Self::Criada | Self::EmAndamento => StatusAnalise::Rascunho,
            Self::Concluida => StatusAnalise::EmRevisao,
            Self::Aprovada => StatusAnalise::Aprovada,
        }
    }
}

/// Cliente de IA de uma sessão.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Cliente {
    ClaudeCode,
    ClaudeDesktop,
    Desconhecido,
}

/// Estado de uma sessão do cliente de IA, vindo dos hooks (#25).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EstadoSessao {
    Ativa,
    /// O cliente espera uma ação do analista (`Notification`).
    AguardandoAnalista,
    /// O agente terminou a resposta (`Stop`).
    Concluida,
    /// A sessão foi fechada (`SessionEnd`). Estado final.
    Encerrada,
}

/// Sessão de um cliente de IA ligada à análise.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sessao {
    /// Identificador da sessão no cliente (o `session_id` dos hooks), para a retomada.
    pub id: String,
    pub cliente: Cliente,
    pub estado: EstadoSessao,
    pub inicio_ms: u64,
    #[serde(default)]
    pub fim_ms: Option<u64>,
}

/// Nível de confiança de uma afirmação (spec, seção 6.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confianca {
    /// Evidência direta.
    Confirmado,
    /// Dedução a partir das evidências listadas.
    Inferido,
    /// Sem evidência suficiente; vira pergunta.
    AConfirmar,
}

/// Estado de uma evidência.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EstadoEvidencia {
    /// Conferida no registro.
    #[default]
    Valida,
    /// O hash do trecho não confere mais com o arquivo (spec, seção 6.5).
    ARevalidar,
}

/// Commit citado como origem de uma regra (#450): o que o criou ou o mudou, com
/// as chaves de issue da mensagem. Complementa a evidência de código, não a
/// substitui. O autor é detalhe técnico: fica no estado e não vai para o
/// documento.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenciaOrigem {
    /// Hash completo.
    pub commit: String,
    /// `AAAA-MM-DD`.
    pub data: String,
    /// A primeira linha da mensagem.
    pub assunto: String,
    /// Chaves de issue tiradas da mensagem pelos padrões do projeto.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chaves: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub autor: Option<String>,
}

/// Trecho do código que sustenta uma afirmação: caminho relativo à raiz do projeto,
/// intervalo de linhas, trecho citado, hash do trecho e commit (spec, seção 6.5).
///
/// O modelo só guarda; quem confere o trecho e calcula o hash é a validação (#20).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Evidencia {
    pub arquivo: CaminhoRelativo,
    pub linhas: Linhas,
    pub trecho: String,
    pub hash: String,
    #[serde(default)]
    pub commit: Option<String>,
    #[serde(default)]
    pub estado: EstadoEvidencia,
}

/// O que a revalidação confere numa evidência: o arquivo, o intervalo citado e o
/// hash dele no registro. Serve às evidências das análises ([`Evidencia`]) e às
/// cópias guardadas nos fundamentos dos requisitos (`cba_kb::frontmatter::Evidencia`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrechoCitado<'a> {
    pub arquivo: &'a CaminhoRelativo,
    pub linhas: Linhas,
    pub hash: &'a str,
}

impl<'a> From<&'a Evidencia> for TrechoCitado<'a> {
    fn from(e: &'a Evidencia) -> Self {
        Self {
            arquivo: &e.arquivo,
            linhas: e.linhas,
            hash: &e.hash,
        }
    }
}

impl<'a> From<&'a cba_kb::frontmatter::Evidencia> for TrechoCitado<'a> {
    fn from(e: &'a cba_kb::frontmatter::Evidencia) -> Self {
        Self {
            arquivo: &e.arquivo,
            linhas: e.linhas,
            hash: &e.hash,
        }
    }
}

/// Estado de uma afirmação, decidido pelo analista no app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "estado", rename_all = "kebab-case")]
pub enum EstadoAfirmacao {
    /// Registrada pelo agente, ainda sem revisão.
    Registrada,
    /// Confirmada pelo analista (vira regra quando a análise é aprovada).
    Confirmada,
    /// Marcada como incorreta, com o comentário do analista.
    Incorreta { comentario: String },
    /// O analista pediu aprofundamento, com o que quer ver detalhado, se disse.
    Aprofundar {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pedido: Option<String>,
    },
    /// Alguma evidência mudou e a afirmação precisa ser revista.
    ARevalidar,
}

/// Afirmação registrada pelo agente (`afirmar`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Afirmacao {
    pub numero: u32,
    /// Seção do documento onde a afirmação entra.
    pub secao: String,
    /// Texto que vai para o documento: o do agente ou, depois de uma edição do
    /// analista ([`Analise::editar_afirmacao`]), o editado.
    pub texto: String,
    /// Texto registrado pelo agente, guardado na primeira edição do analista. Só
    /// existe quando o texto foi editado.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texto_original: Option<String>,
    pub confianca: Confianca,
    #[serde(default)]
    pub evidencias: Vec<Evidencia>,
    /// Evidências de dados: resultados de consultas ao banco citados (#440). Valem
    /// para a data em que foram tiradas; a revalidação não as reexecuta.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dados: Vec<EvidenciaDados>,
    /// Commits citados como origem da regra (#450): evidência complementar, ao
    /// lado da evidência de código, com a demanda que pediu o comportamento.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub origens: Vec<EvidenciaOrigem>,
    #[serde(flatten)]
    pub estado: EstadoAfirmacao,
    /// Estado da afirmação antes de a revalidação a marcar como a revalidar. Volta a
    /// valer quando todas as evidências voltam a conferir ([`Analise::revalidar`]).
    /// Só existe enquanto a marca for da revalidação: a decisão do analista apaga.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub antes_de_revalidar: Option<EstadoAfirmacao>,
    /// Contestação da verificação independente de um workflow
    /// ([`Analise::contestar_afirmacao`]): fica até o analista decidir.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contestacao: Option<Contestacao>,
    /// Sessão que registrou, quando conhecida.
    #[serde(default)]
    pub sessao: Option<String>,
    pub registrada_ms: u64,
}

/// Dados de uma afirmação nova.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NovaAfirmacao {
    pub secao: String,
    pub texto: String,
    pub confianca: Confianca,
    pub evidencias: Vec<Evidencia>,
    pub sessao: Option<String>,
}

/// Estado de uma pergunta para o solicitante.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "estado", rename_all = "kebab-case")]
pub enum EstadoPergunta {
    Aberta,
    Respondida { resposta: String },
    Descartada,
}

/// O que uma pergunta pede ao negócio (#452): uma dúvida factual, que o código
/// não responde, ou uma decisão entre opções, que vai para a seção "Decisões
/// para o negócio", no topo do documento.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoPergunta {
    /// Padrão, inclusive nas análises gravadas antes da #452.
    #[default]
    Duvida,
    Decisao,
}

impl TipoPergunta {
    pub fn e_duvida(&self) -> bool {
        *self == Self::Duvida
    }
}

/// Uma opção de uma decisão para o negócio, com o efeito de escolhê-la ("revoga
/// a regra da DEM-12", "mantém a exceção para pessoa jurídica").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpcaoDecisao {
    pub texto: String,
    pub efeito: String,
}

/// Quantas opções uma decisão tem: de [`MIN_OPCOES`] a [`MAX_OPCOES`].
pub const MIN_OPCOES: usize = 2;
pub const MAX_OPCOES: usize = 4;

/// Pergunta em aberto (`perguntar`): uma dúvida ou uma decisão para o negócio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pergunta {
    pub numero: u32,
    pub texto: String,
    /// Dúvida ou decisão (#452). Ausente nas análises antigas: dúvida.
    #[serde(default, skip_serializing_if = "TipoPergunta::e_duvida")]
    pub tipo: TipoPergunta,
    /// Opções da decisão, com o efeito de cada uma. Vazio numa dúvida.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub opcoes: Vec<OpcaoDecisao>,
    /// A opção que o agente recomenda e por quê, se recomenda alguma.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recomendacao: Option<String>,
    /// Afirmação que originou a pergunta (confiança `a_confirmar`), ou a que a
    /// pergunta ou a decisão se refere, se houver.
    #[serde(default)]
    pub afirmacao: Option<u32>,
    #[serde(flatten)]
    pub estado: EstadoPergunta,
    /// A resposta já foi enviada ao agente pelo app ("Enviar respostas").
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub resposta_enviada: bool,
    #[serde(default)]
    pub sessao: Option<String>,
    pub registrada_ms: u64,
    /// Item de que o analista fez a pergunta ("Virar pergunta"), se houver.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origem: Option<OrigemPergunta>,
    /// Evidências do item de origem.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidencias: Vec<Evidencia>,
    /// A quem a pergunta se dirige, escolhido pelo analista na pauta de perguntas
    /// (#123). Sem ele, a pergunta fica no grupo "sem destinatário".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destinatario: Option<Destinatario>,
    /// Quem informou a resposta, quando e de onde, se ela veio pela pauta (#123).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub informada: Option<Informacao>,
    /// Verificação em dados que responde à pergunta (#453), se houver: o leitor
    /// com acesso ao banco roda a consulta no lugar de esperar o solicitante.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verificacao: Option<u32>,
}

impl Pergunta {
    /// Uma decisão para o negócio (#452), e não uma dúvida.
    pub fn e_decisao(&self) -> bool {
        self.tipo == TipoPergunta::Decisao
    }
}

/// Opções e recomendação de uma decisão nova ([`Analise::registrar_decisao`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NovaDecisao {
    pub opcoes: Vec<OpcaoDecisao>,
    pub recomendacao: Option<String>,
}

/// Item da análise que o analista transformou em pergunta ("Virar pergunta",
/// #119). Achados, relações inferidas e mudanças acrescentam variantes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "kebab-case")]
pub enum OrigemPergunta {
    /// Achado do ciclo de vida de um diagrama de estados
    /// ([`crate::diagramas::Diagrama::achados`]), pelo id.
    AchadoDiagrama { diagrama: u32, achado: String },
    /// Aresta de um diagrama, pelas chaves das pontas: a relação inferida do
    /// modelo de dados conceitual (#120).
    Aresta {
        diagrama: u32,
        de: String,
        para: String,
    },
}

impl OrigemPergunta {
    /// Como a origem aparece para o analista (`achado inalcancavel:X de D-1`).
    pub fn descricao(&self) -> String {
        match self {
            Self::AchadoDiagrama { diagrama, achado } => {
                format!("achado `{achado}` do diagrama D-{diagrama}")
            }
            Self::Aresta { diagrama, de, para } => {
                format!("relação `{de}` → `{para}` do diagrama D-{diagrama}")
            }
        }
    }
}

/// Sugestão de alteração (`registrar_sugestao`, spec, seção 4.6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sugestao {
    pub numero: u32,
    /// Documento da sugestão na base (`S-NNNN`, em `sugestoes/`), quando criado.
    #[serde(default)]
    pub id: Option<Id>,
    #[serde(default)]
    pub titulo: String,
    pub arquivo: CaminhoRelativo,
    pub trecho_atual: String,
    pub trecho_proposto: String,
    pub motivo: String,
    pub impacto: String,
    /// Exemplo com números do antes e depois (spec, seção 4.6).
    #[serde(default)]
    pub exemplo: Option<String>,
    /// Onde está o trecho atual, conferido no registro (como uma evidência).
    #[serde(default)]
    pub evidencia: Option<Evidencia>,
    pub estado: StatusSugestao,
    #[serde(default)]
    pub sessao: Option<String>,
    pub registrada_ms: u64,
}

/// Dados de uma sugestão nova.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NovaSugestao {
    /// Documento da sugestão, se já reservado.
    pub id: Option<Id>,
    pub titulo: String,
    pub arquivo: CaminhoRelativo,
    pub trecho_atual: String,
    pub trecho_proposto: String,
    pub motivo: String,
    pub impacto: String,
    pub exemplo: Option<String>,
    pub evidencia: Option<Evidencia>,
    pub sessao: Option<String>,
}

/// Estado de um termo proposto para o glossário.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EstadoTermo {
    /// Proposto pelo agente; vira entrada do glossário se aceito na aprovação.
    Proposto,
    Aceito,
    Recusado,
}

/// Termo de negócio proposto para o glossário (`propor_termo`, spec, seções 6.1 e
/// 7.4). Fica na análise até a aprovação, quando o analista decide se entra no
/// glossário.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TermoProposto {
    pub numero: u32,
    pub termo: String,
    /// Definição que vai para o glossário: a do agente ou, depois de uma edição do
    /// analista ([`Analise::editar_termo`]), a editada.
    pub definicao: String,
    /// Definição proposta pelo agente, guardada na primeira edição do analista. Só
    /// existe quando a definição foi editada.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub definicao_original: Option<String>,
    #[serde(default)]
    pub sinonimos: Vec<String>,
    /// Onde o termo vive no código: entidades, tabelas, telas, serviços, documentos.
    #[serde(default)]
    pub onde_vive: Vec<String>,
    #[serde(default)]
    pub area: Option<String>,
    #[serde(default)]
    pub evidencias: Vec<Evidencia>,
    pub estado: EstadoTermo,
    #[serde(default)]
    pub sessao: Option<String>,
    pub registrada_ms: u64,
}

/// Dados de um termo novo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NovoTermo {
    pub termo: String,
    pub definicao: String,
    pub sinonimos: Vec<String>,
    pub onde_vive: Vec<String>,
    pub area: Option<String>,
    pub evidencias: Vec<Evidencia>,
    pub sessao: Option<String>,
}

/// O que [`Analise::revalidar`] mudou.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Revalidada {
    /// Evidências que deixaram de conferir.
    pub evidencias_marcadas: usize,
    /// Evidências que voltaram a conferir.
    pub evidencias_restauradas: usize,
    /// Afirmações que passaram a a revalidar, pelo número.
    pub afirmacoes_marcadas: Vec<u32>,
    /// Afirmações que voltaram ao estado anterior, pelo número.
    pub afirmacoes_restauradas: Vec<u32>,
    /// Fundamentos de critérios, cenários e tabelas que passaram a ter evidência que
    /// não confere (contados por item: o mesmo fundamento em dois itens conta duas
    /// vezes).
    pub fundamentos_marcados: usize,
    /// Fundamentos cujas evidências voltaram todas a conferir.
    pub fundamentos_restaurados: usize,
    /// Critérios, cenários e tabelas que passaram a a revalidar (#169).
    pub itens_marcados: Vec<ItemRequisito>,
    /// Critérios, cenários e tabelas que voltaram ao estado anterior.
    pub itens_restaurados: Vec<ItemRequisito>,
}

impl Revalidada {
    /// Alguma coisa mudou.
    pub fn mudou(&self) -> bool {
        self.evidencias_marcadas
            + self.evidencias_restauradas
            + self.fundamentos_marcados
            + self.fundamentos_restaurados
            > 0
            || !self.afirmacoes_marcadas.is_empty()
            || !self.afirmacoes_restauradas.is_empty()
            || !self.itens_marcados.is_empty()
            || !self.itens_restaurados.is_empty()
    }

    fn item(&mut self, item: ItemRequisito, mudanca: Option<bool>) {
        match mudanca {
            Some(true) => self.itens_marcados.push(item),
            Some(false) => self.itens_restaurados.push(item),
            None => {}
        }
    }
}

/// Confere as evidências dos fundamentos de um item de requisito e atualiza
/// [`Revalidacao::fundamentos_a_revalidar`]. Devolve se algum fundamento acabou de
/// deixar de conferir. Fundamento sem evidência não é marcado; o que tem evidência
/// que não se sabe conferir (`None`) fica como está.
fn revalidar_fundamentos(
    fundamentos: &[Fundamento],
    marca: &mut Revalidacao,
    confere: &impl Fn(TrechoCitado<'_>) -> Option<bool>,
    r: &mut Revalidada,
) -> bool {
    let mut marcou = false;
    for f in fundamentos {
        let rotulo = f.rotulo();
        let resultados: Vec<Option<bool>> = f
            .evidencias()
            .iter()
            .map(|e| confere(TrechoCitado::from(e)))
            .collect();
        let marcado = marca.fundamentos_a_revalidar.contains(&rotulo);
        if !marcado && resultados.contains(&Some(false)) {
            marca.fundamentos_a_revalidar.push(rotulo);
            r.fundamentos_marcados += 1;
            marcou = true;
        } else if marcado && !resultados.is_empty() && resultados.iter().all(|x| *x == Some(true)) {
            marca.fundamentos_a_revalidar.retain(|x| *x != rotulo);
            r.fundamentos_restaurados += 1;
        }
    }
    marcou
}

/// Estado completo de uma análise.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Analise {
    pub formato: u32,
    pub id: Id,
    /// Slug do projeto.
    pub projeto: String,
    pub fluxo: Fluxo,
    pub titulo: String,
    /// Entrada do analista: a pergunta, a funcionalidade ou o texto da demanda.
    pub entrada: String,
    pub estado: EstadoAnalise,
    /// Documento da análise, relativo à raiz do projeto na base.
    pub documento: CaminhoRelativo,
    /// Sobe a cada gravação. O app usa para saber se precisa reler.
    pub versao: u64,
    pub criada_ms: u64,
    pub atualizada_ms: u64,
    #[serde(default)]
    pub sessoes: Vec<Sessao>,
    #[serde(default)]
    pub afirmacoes: Vec<Afirmacao>,
    #[serde(default)]
    pub perguntas: Vec<Pergunta>,
    #[serde(default)]
    pub sugestoes: Vec<Sugestao>,
    #[serde(default)]
    pub termos: Vec<TermoProposto>,
    /// Reunião analisada (fluxo `reuniao`): a ata em
    /// `demandas/D-NNNN-<slug>/reunioes/R-NNNN.md`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reuniao: Option<IdReuniao>,
    /// Parecer de revisão (fluxo `revisar`): achados, verificação INVEST e
    /// veredito ([`crate::parecer`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parecer: Option<Parecer>,
    /// Análise de origem (fluxo `historias`): de onde vêm as afirmações e as
    /// perguntas citadas pelos critérios (`A-0193/4`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origem: Option<Id>,
    /// Histórias de usuário (fluxo `historias`, [`crate::historias`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub historias: Vec<Historia>,
    /// Tabelas de decisão (fluxo `cenarios`, [`crate::cenarios`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tabelas: Vec<TabelaDecisao>,
    /// Cenários de teste (fluxo `cenarios`, [`crate::cenarios`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cenarios: Vec<Cenario>,
    /// Diagramas registrados ([`crate::diagramas`]), que o app transforma em
    /// Mermaid na montagem do documento.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub diagramas: Vec<Diagrama>,
    /// Funcionalidade do mapa a que a análise se refere (aberta pelo painel da
    /// funcionalidade). No fluxo `explicar`, a que ela explica (fluxo `explicar`
    /// aberto pela lista de funcionalidades, #208). Aprovada, o documento negocial
    /// vai para `funcionalidades/<area>/<tema>/` e fica ligado ao item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub funcionalidade: Option<IdFuncionalidade>,
    /// Passo a passo do manual do usuário (fluxo `manual`, [`crate::manual`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub passos: Vec<PassoManual>,
    /// Como a sessão conduz a análise (#371): simples, pelo roteiro, ou pelo
    /// workflow `cba-<tipo>`.
    #[serde(default, skip_serializing_if = "Conducao::simples")]
    pub conducao: Conducao,
    /// Execução mais recente do workflow, gravada pelo receptor de hooks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<ExecucaoWorkflow>,
    /// Por que a análise pedida com workflow seguiu pela condução simples
    /// ("Conduzida sem workflow: <motivo>", spec, seção 3.8).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aviso_conducao: Option<String>,
    /// Protótipo de telas (fluxo `prototipo`, [`crate::prototipo`]): o pedido do
    /// analista e as telas afetadas, com os elementos.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prototipo: Option<Prototipo>,
    /// Banco ligado pelo analista nesta análise (#440): só com ele o agente vê
    /// `consultar_dados` ([`crate::consultas`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub banco: Option<BancoLigado>,
    /// Todas as consultas ao banco pedidas nesta análise, aprovadas ou recusadas,
    /// sem os valores ([`crate::consultas`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub consultas: Vec<ConsultaDados>,
    /// Verificações em dados (#453): as consultas que quem tem acesso ao banco
    /// roda para confirmar o diagnóstico e medir a abrangência, escritas no
    /// documento ([`crate::verificacoes`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub verificacoes: Vec<VerificacaoDados>,
    /// Código usado pela sessão iniciada pelo app (#434): por repositório, se a
    /// pasta foi atualizada e o commit em uso ([`crate::codigo_da_sessao`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub codigo_da_sessao: Option<CodigoDaSessao>,
}

/// Operação recusada pelo modelo. As mensagens se dirigem a quem chamou (o agente
/// ou o analista) e dizem como corrigir.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ErroModelo {
    #[error("o campo `{0}` não pode ficar vazio")]
    CampoVazio(&'static str),
    #[error(
        "uma afirmação com confiança `confirmado` precisa de ao menos uma evidência; \
         cite o trecho do código ou use `inferido` ou `a_confirmar`"
    )]
    ConfirmadoSemEvidencia,
    #[error(
        "uma decisão tem de {MIN_OPCOES} a {MAX_OPCOES} opções, cada uma com o texto e o \
         efeito (recebidas: {0}); se não há opções a escolher, registre uma dúvida"
    )]
    OpcoesDaDecisao(usize),
    #[error("a análise {0} já foi aprovada e não aceita registros novos")]
    AnaliseAprovada(Id),
    #[error("a análise {id} está em `{estado:?}` e não pode passar para `{destino:?}`")]
    TransicaoDaAnalise {
        id: Id,
        estado: EstadoAnalise,
        destino: EstadoAnalise,
    },
    #[error("a sessão `{0}` não está ligada a esta análise")]
    SessaoDesconhecida(String),
    #[error("a sessão `{id}` está em `{estado:?}` e não pode passar para `{destino:?}`")]
    TransicaoDaSessao {
        id: String,
        estado: EstadoSessao,
        destino: EstadoSessao,
    },
    #[error("não existe {tipo} número {numero} nesta análise")]
    ItemDesconhecido { tipo: &'static str, numero: u32 },
    #[error("{tipo} número {numero} já foi decidida e não muda mais de estado")]
    ItemDecidido { tipo: &'static str, numero: u32 },
    #[error(
        "o termo `{termo}` já foi proposto nesta análise (número {numero}); \
         não registre de novo"
    )]
    TermoRepetido { termo: String, numero: u32 },
    #[error("a pergunta número {0} não foi respondida: não há resposta para enviar")]
    PerguntaSemResposta(u32),
    #[error(
        "a análise {0} não é uma revisão de requisito: achados, INVEST e veredito só \
         valem no fluxo `revisar`"
    )]
    ForaDaRevisao(Id),
    #[error(
        "o achado de {0} precisa de ao menos uma evidência do código que mostre o que \
         o sistema faz"
    )]
    AchadoSemEvidencia(&'static str),
    #[error("o critério INVEST `{0}` aparece mais de uma vez")]
    CriterioRepetido(&'static str),
    #[error(
        "a análise {0} não é do fluxo `historias`; histórias e critérios de aceite são \
         registrados numa análise de histórias (iniciar_analise com fluxo `historias`)"
    )]
    ForaDoFluxoDeHistorias(Id),
    #[error(
        "todo critério de aceite precisa de ao menos uma origem: cite a afirmação \
         (`afirmacoes`, o número na análise de origem ou A-NNNN/n) ou a regra \
         (`regras`, RN-<SIGLA>-NNN) que o sustenta"
    )]
    CriterioSemFundamento,
    #[error("a história {0} não existe nesta análise; confira o identificador (HU-NNNN)")]
    HistoriaDesconhecida(IdHistoria),
    #[error("a história {0} já foi registrada nesta análise")]
    HistoriaRepetida(IdHistoria),
    #[error(
        "a história {0} foi descartada ou quebrada em fatias e não muda mais; registre \
         uma história nova, se preciso"
    )]
    HistoriaFechada(IdHistoria),
    #[error(
        "a análise {0} não é do fluxo `cenarios`; tabelas de decisão e cenários de teste \
         são registrados numa análise de cenários (iniciar_analise com fluxo `cenarios`)"
    )]
    ForaDoFluxoDeCenarios(Id),
    #[error(
        "todo {0} precisa de ao menos uma origem: cite a regra (`regras`, \
         RN-<SIGLA>-NNN) ou a afirmação (`afirmacoes`, o número na análise de origem ou \
         A-NNNN/n) de que ele foi derivado"
    )]
    ItemSemFundamento(&'static str),
    #[error("o cenário {0} não existe nesta análise; confira o identificador (CT-NNNN)")]
    CenarioDesconhecido(IdCenario),
    #[error("o cenário {0} já foi registrado nesta análise")]
    CenarioRepetido(IdCenario),
    #[error("tabela de decisão recusada: {0}")]
    TabelaInvalida(String),
    #[error(
        "o cenário de {0} precisa do `limite`: a grandeza, o valor como está no código e \
         a evidência do trecho que o define"
    )]
    CenarioSemLimite(&'static str),
    #[error(
        "o limite vem de configuração (`{0}`), fora do código: o cenário fica \
         \"a confirmar\" e precisa de `pergunta` (registre-a com `perguntar` e cite-a)"
    )]
    LimiteDeConfiguracaoSemPergunta(String),
    #[error(
        "o valor do limite `{valor}` não aparece no trecho citado ({trechos}); cite o \
         trecho do código que define o limite ou, se o valor vem de tabela de parâmetros \
         ou de configuração, informe `configuracao` e a `pergunta`"
    )]
    LimiteForaDaEvidencia { valor: String, trechos: String },
    #[error(
        "o cenário de tabela de decisão aponta uma coluna (`tabela`: TD-n/Rn) da tabela \
         registrada; {0}"
    )]
    ColunaInvalida(String),
    #[error("consulta recusada: {0}")]
    ConsultaRecusada(String),
    #[error(
        "a análise {0} não é uma análise de impacto: as verificações em dados só entram \
         no documento da análise de impacto"
    )]
    ForaDoImpacto(Id),
    #[error("verificação recusada: {0}")]
    VerificacaoInvalida(String),
    #[error("diagrama recusado: {0}")]
    DiagramaInvalido(String),
    #[error("o {origem} já virou a pergunta {numero}")]
    OrigemJaPerguntada { origem: String, numero: u32 },
    #[error("o {0} não existe mais nesta análise")]
    OrigemDesconhecida(String),
    #[error(
        "a análise {0} não é do fluxo `manual`; os passos do manual do usuário são \
         registrados na análise aberta por \"Gerar manual do usuário\" no painel da \
         funcionalidade"
    )]
    ForaDoFluxoDoManual(Id),
    #[error("passo recusado: {0}")]
    PassoInvalido(String),
    #[error(
        "a análise {0} não é do fluxo `prototipo`; as telas do protótipo são \
         registradas numa análise de protótipo (iniciar_analise com fluxo `prototipo`)"
    )]
    ForaDoFluxoDePrototipo(Id),
    #[error(
        "a tela `{nome}` já foi registrada nesta análise (TL-{numero}); acrescente \
         elementos a ela com `registrar_elemento_tela`"
    )]
    TelaRepetida { nome: String, numero: u32 },
    #[error("tela recusada: {0}")]
    TelaInvalida(String),
    #[error(
        "o protótipo com a ferramenta de design hospedada do Claude envia as telas, os \
         elementos e os tokens CSS do projeto para fora do ambiente e exige a confirmação \
         explícita do analista, dada no app (Nova análise > Protótipo de telas > Design do \
         Claude, hospedado); sem ela, use o HTML local ou o design local"
    )]
    EnvioNaoConfirmado,
    #[error(
        "a análise {0} não está no modo de design hospedado: nada é enviado para fora do \
         ambiente. Gere as telas aqui e grave com `gravar_html_tela`"
    )]
    ForaDoDesignHospedado(Id),
}

fn exigir(campo: &'static str, valor: &str) -> Result<(), ErroModelo> {
    if valor.trim().is_empty() {
        Err(ErroModelo::CampoVazio(campo))
    } else {
        Ok(())
    }
}

fn proximo<T>(itens: &[T], numero: impl Fn(&T) -> u32) -> u32 {
    itens.iter().map(numero).max().unwrap_or(0) + 1
}

impl Analise {
    /// Análise nova, em [`EstadoAnalise::Criada`], com o documento em
    /// `analises/<id>.md`.
    pub fn nova(
        id: Id,
        projeto: impl Into<String>,
        fluxo: Fluxo,
        titulo: impl Into<String>,
        entrada: impl Into<String>,
        agora_ms: u64,
    ) -> Self {
        Self {
            formato: VERSAO_DO_FORMATO,
            documento: id.arquivo(),
            id,
            projeto: projeto.into(),
            fluxo,
            titulo: titulo.into(),
            entrada: entrada.into(),
            estado: EstadoAnalise::Criada,
            versao: 1,
            criada_ms: agora_ms,
            atualizada_ms: agora_ms,
            sessoes: Vec::new(),
            afirmacoes: Vec::new(),
            perguntas: Vec::new(),
            sugestoes: Vec::new(),
            termos: Vec::new(),
            reuniao: None,
            parecer: None,
            origem: None,
            historias: Vec::new(),
            tabelas: Vec::new(),
            cenarios: Vec::new(),
            diagramas: Vec::new(),
            funcionalidade: None,
            passos: Vec::new(),
            conducao: Conducao::Simples,
            workflow: None,
            aviso_conducao: None,
            prototipo: None,
            banco: None,
            consultas: Vec::new(),
            verificacoes: Vec::new(),
            codigo_da_sessao: None,
        }
    }

    /// Registros movem a análise para em andamento; aprovada não aceita mais nada.
    pub(crate) fn aceitar_registro(&mut self) -> Result<(), ErroModelo> {
        match self.estado {
            EstadoAnalise::Aprovada => Err(ErroModelo::AnaliseAprovada(self.id.clone())),
            _ => {
                self.estado = EstadoAnalise::EmAndamento;
                Ok(())
            }
        }
    }

    fn transicao(&mut self, permitido: bool, destino: EstadoAnalise) -> Result<(), ErroModelo> {
        if !permitido {
            return Err(ErroModelo::TransicaoDaAnalise {
                id: self.id.clone(),
                estado: self.estado,
                destino,
            });
        }
        self.estado = destino;
        Ok(())
    }

    /// O agente começou a trabalhar na análise (`iniciar_analise`): criada passa a
    /// em andamento. Em andamento e concluída ficam como estão (a concluída volta a
    /// em andamento no primeiro registro novo). Aprovada recusa.
    pub fn iniciar(&mut self) -> Result<(), ErroModelo> {
        match self.estado {
            EstadoAnalise::Aprovada => Err(ErroModelo::AnaliseAprovada(self.id.clone())),
            EstadoAnalise::Criada => {
                self.estado = EstadoAnalise::EmAndamento;
                Ok(())
            }
            EstadoAnalise::EmAndamento | EstadoAnalise::Concluida => Ok(()),
        }
    }

    /// Fecha a rodada: em andamento → concluída.
    pub fn concluir(&mut self) -> Result<(), ErroModelo> {
        let ok = matches!(
            self.estado,
            EstadoAnalise::EmAndamento | EstadoAnalise::Concluida
        );
        self.transicao(ok, EstadoAnalise::Concluida)
    }

    /// Aprovação do analista: concluída → aprovada.
    pub fn aprovar(&mut self) -> Result<(), ErroModelo> {
        let ok = self.estado == EstadoAnalise::Concluida;
        self.transicao(ok, EstadoAnalise::Aprovada)
    }

    /// Liga uma sessão à análise, ou reativa uma já ligada (retomada). Uma sessão
    /// encerrada que volta (`claude --resume`) também é reativada. Como em
    /// [`Analise::iniciar`], só a criada passa a em andamento: ligar uma sessão (ler a
    /// análise de origem das histórias, retomar a conversa) não reabre a concluída;
    /// quem a reabre é um registro novo (#222).
    pub fn iniciar_sessao(
        &mut self,
        id: &str,
        cliente: Cliente,
        agora_ms: u64,
    ) -> Result<(), ErroModelo> {
        exigir("sessao", id)?;
        self.iniciar()?;
        match self.sessoes.iter_mut().find(|s| s.id == id) {
            Some(s) => {
                s.estado = EstadoSessao::Ativa;
                s.fim_ms = None;
                if cliente != Cliente::Desconhecido {
                    s.cliente = cliente;
                }
            }
            None => self.sessoes.push(Sessao {
                id: id.to_owned(),
                cliente,
                estado: EstadoSessao::Ativa,
                inicio_ms: agora_ms,
                fim_ms: None,
            }),
        }
        Ok(())
    }

    /// Muda o estado de uma sessão ligada. Encerrada é final (só
    /// [`Analise::iniciar_sessao`] a reabre).
    pub fn atualizar_sessao(
        &mut self,
        id: &str,
        destino: EstadoSessao,
        agora_ms: u64,
    ) -> Result<(), ErroModelo> {
        let sessao = self
            .sessoes
            .iter_mut()
            .find(|s| s.id == id)
            .ok_or_else(|| ErroModelo::SessaoDesconhecida(id.to_owned()))?;
        if sessao.estado == EstadoSessao::Encerrada && destino != EstadoSessao::Encerrada {
            return Err(ErroModelo::TransicaoDaSessao {
                id: id.to_owned(),
                estado: sessao.estado,
                destino,
            });
        }
        sessao.estado = destino;
        if destino == EstadoSessao::Encerrada {
            sessao.fim_ms.get_or_insert(agora_ms);
        }
        Ok(())
    }

    /// Registra uma afirmação e devolve o número dela.
    pub fn registrar_afirmacao(
        &mut self,
        nova: NovaAfirmacao,
        agora_ms: u64,
    ) -> Result<u32, ErroModelo> {
        self.registrar_afirmacao_com_dados(nova, Vec::new(), agora_ms)
    }

    /// Como [`Analise::registrar_afirmacao`], com evidências de dados (#440). Uma
    /// afirmação confirmada precisa de ao menos uma evidência, de código ou de dados.
    pub fn registrar_afirmacao_com_dados(
        &mut self,
        nova: NovaAfirmacao,
        dados: Vec<EvidenciaDados>,
        agora_ms: u64,
    ) -> Result<u32, ErroModelo> {
        self.registrar_afirmacao_com_evidencias(nova, dados, Vec::new(), agora_ms)
    }

    /// Como [`Analise::registrar_afirmacao_com_dados`], com os commits citados como
    /// origem da regra (#450). A origem não sustenta sozinha uma afirmação
    /// confirmada: a evidência continua sendo o código (ou os dados).
    pub fn registrar_afirmacao_com_evidencias(
        &mut self,
        nova: NovaAfirmacao,
        dados: Vec<EvidenciaDados>,
        origens: Vec<EvidenciaOrigem>,
        agora_ms: u64,
    ) -> Result<u32, ErroModelo> {
        exigir("secao", &nova.secao)?;
        exigir("texto", &nova.texto)?;
        if nova.confianca == Confianca::Confirmado && nova.evidencias.is_empty() && dados.is_empty()
        {
            return Err(ErroModelo::ConfirmadoSemEvidencia);
        }
        self.aceitar_registro()?;
        let numero = proximo(&self.afirmacoes, |a| a.numero);
        self.afirmacoes.push(Afirmacao {
            numero,
            secao: nova.secao.trim().to_owned(),
            texto: nova.texto.trim().to_owned(),
            texto_original: None,
            confianca: nova.confianca,
            evidencias: nova.evidencias,
            dados,
            origens,
            estado: EstadoAfirmacao::Registrada,
            antes_de_revalidar: None,
            contestacao: None,
            sessao: nova.sessao,
            registrada_ms: agora_ms,
        });
        Ok(numero)
    }

    /// Contestação da verificação independente (`contestar_afirmacao`, #371): guarda
    /// a [`Contestacao`] na afirmação e a marca como a revalidar, sem apagar nada. A
    /// marca é como a do analista (sem [`Afirmacao::antes_de_revalidar`]): a
    /// revalidação pelo hash não a desfaz. Uma afirmação já decidida pelo analista
    /// (confirmada ou incorreta) fica no estado dele, só com a contestação ao lado.
    /// Contestar de novo substitui a contestação anterior (a retomada do workflow não
    /// duplica nada). Devolve se a afirmação passou a a revalidar.
    pub fn contestar_afirmacao(
        &mut self,
        numero: u32,
        contestacao: Contestacao,
    ) -> Result<bool, ErroModelo> {
        exigir("motivo", &contestacao.motivo)?;
        if self.estado == EstadoAnalise::Aprovada {
            return Err(ErroModelo::AnaliseAprovada(self.id.clone()));
        }
        let a = self
            .afirmacoes
            .iter_mut()
            .find(|a| a.numero == numero)
            .ok_or(ErroModelo::ItemDesconhecido {
                tipo: "afirmação",
                numero,
            })?;
        let marcou = matches!(
            a.estado,
            EstadoAfirmacao::Registrada | EstadoAfirmacao::Aprofundar { .. }
        );
        if marcou {
            a.estado = EstadoAfirmacao::ARevalidar;
            a.antes_de_revalidar = None;
        }
        a.contestacao = Some(Contestacao {
            motivo: contestacao.motivo.trim().to_owned(),
            ..contestacao
        });
        Ok(marcou)
    }

    /// Contestação da verificação independente de um achado da revisão
    /// (`contestar_achado`, #371). O achado fica no parecer, a revalidar, com a
    /// contestação ao lado, até o analista descartá-lo ou mantê-lo. Contestar de novo
    /// substitui a contestação anterior.
    pub fn contestar_achado(
        &mut self,
        numero: u32,
        contestacao: Contestacao,
    ) -> Result<(), ErroModelo> {
        exigir("motivo", &contestacao.motivo)?;
        if self.estado == EstadoAnalise::Aprovada {
            return Err(ErroModelo::AnaliseAprovada(self.id.clone()));
        }
        let achado = self
            .parecer_mut()?
            .achados
            .iter_mut()
            .find(|a| a.numero == numero)
            .ok_or(ErroModelo::ItemDesconhecido {
                tipo: "achado",
                numero,
            })?;
        achado.contestacao = Some(Contestacao {
            motivo: contestacao.motivo.trim().to_owned(),
            ..contestacao
        });
        Ok(())
    }

    /// Decisão do analista sobre uma afirmação (ou marcação de revalidação).
    pub fn marcar_afirmacao(
        &mut self,
        numero: u32,
        estado: EstadoAfirmacao,
    ) -> Result<(), ErroModelo> {
        if let EstadoAfirmacao::Incorreta { comentario } = &estado {
            exigir("comentario", comentario)?;
        }
        // Pedido em branco é o mesmo que nenhum.
        let estado = match estado {
            EstadoAfirmacao::Aprofundar { pedido } => EstadoAfirmacao::Aprofundar {
                pedido: pedido
                    .map(|p| p.trim().to_string())
                    .filter(|p| !p.is_empty()),
            },
            outro => outro,
        };
        let a = self
            .afirmacoes
            .iter_mut()
            .find(|a| a.numero == numero)
            .ok_or(ErroModelo::ItemDesconhecido {
                tipo: "afirmação",
                numero,
            })?;
        a.estado = estado;
        a.antes_de_revalidar = None;
        Ok(())
    }

    /// Edição do analista no texto de uma afirmação. Seção, confiança, evidências e
    /// estado ficam como estão; o texto do agente fica em
    /// [`Afirmacao::texto_original`] (na primeira edição). Voltar ao texto original
    /// apaga a marca de edição. Aprovada não aceita edição.
    pub fn editar_afirmacao(&mut self, numero: u32, texto: &str) -> Result<(), ErroModelo> {
        exigir("texto", texto)?;
        if self.estado == EstadoAnalise::Aprovada {
            return Err(ErroModelo::AnaliseAprovada(self.id.clone()));
        }
        let a = self
            .afirmacoes
            .iter_mut()
            .find(|a| a.numero == numero)
            .ok_or(ErroModelo::ItemDesconhecido {
                tipo: "afirmação",
                numero,
            })?;
        let texto = texto.trim();
        if a.texto == texto {
            return Ok(());
        }
        let original = a.texto_original.take().unwrap_or_else(|| a.texto.clone());
        if original != texto {
            a.texto_original = Some(original);
        }
        a.texto = texto.to_owned();
        Ok(())
    }

    /// Registra uma pergunta (dúvida) para o solicitante e devolve o número dela.
    pub fn registrar_pergunta(
        &mut self,
        texto: &str,
        afirmacao: Option<u32>,
        sessao: Option<String>,
        agora_ms: u64,
    ) -> Result<u32, ErroModelo> {
        self.registrar_pergunta_do_tipo(texto, NovaDecisao::default(), afirmacao, sessao, agora_ms)
    }

    /// Registra uma decisão para o negócio (#452), com as opções e o efeito de
    /// cada uma, e devolve o número dela (a numeração é a das perguntas).
    pub fn registrar_decisao(
        &mut self,
        texto: &str,
        decisao: NovaDecisao,
        afirmacao: Option<u32>,
        sessao: Option<String>,
        agora_ms: u64,
    ) -> Result<u32, ErroModelo> {
        if !(MIN_OPCOES..=MAX_OPCOES).contains(&decisao.opcoes.len()) {
            return Err(ErroModelo::OpcoesDaDecisao(decisao.opcoes.len()));
        }
        for o in &decisao.opcoes {
            exigir("opcoes.texto", &o.texto)?;
            exigir("opcoes.efeito", &o.efeito)?;
        }
        self.registrar_pergunta_do_tipo(texto, decisao, afirmacao, sessao, agora_ms)
    }

    /// Dúvida (sem opções) ou decisão (com opções, já conferidas).
    fn registrar_pergunta_do_tipo(
        &mut self,
        texto: &str,
        decisao: NovaDecisao,
        afirmacao: Option<u32>,
        sessao: Option<String>,
        agora_ms: u64,
    ) -> Result<u32, ErroModelo> {
        exigir("texto", texto)?;
        if let Some(n) = afirmacao
            && !self.afirmacoes.iter().any(|a| a.numero == n)
        {
            return Err(ErroModelo::ItemDesconhecido {
                tipo: "afirmação",
                numero: n,
            });
        }
        self.aceitar_registro()?;
        let numero = proximo(&self.perguntas, |p| p.numero);
        let tipo = if decisao.opcoes.is_empty() {
            TipoPergunta::Duvida
        } else {
            TipoPergunta::Decisao
        };
        self.perguntas.push(Pergunta {
            numero,
            texto: texto.trim().to_owned(),
            tipo,
            opcoes: decisao
                .opcoes
                .into_iter()
                .map(|o| OpcaoDecisao {
                    texto: o.texto.trim().to_owned(),
                    efeito: o.efeito.trim().to_owned(),
                })
                .collect(),
            recomendacao: decisao
                .recomendacao
                .map(|r| r.trim().to_owned())
                .filter(|r| !r.is_empty()),
            afirmacao,
            estado: EstadoPergunta::Aberta,
            resposta_enviada: false,
            sessao,
            registrada_ms: agora_ms,
            origem: None,
            evidencias: Vec::new(),
            destinatario: None,
            informada: None,
            verificacao: None,
        });
        Ok(numero)
    }

    /// "Virar pergunta" (#119): o analista registra uma pergunta a partir de um
    /// item da análise, com o texto (já editado) e as evidências do item. A
    /// análise fica no estado em que está, porque a pergunta não impede a
    /// aprovação; aprovada recusa. A mesma origem não vira pergunta duas vezes.
    pub fn virar_pergunta(
        &mut self,
        texto: &str,
        origem: OrigemPergunta,
        agora_ms: u64,
    ) -> Result<u32, ErroModelo> {
        exigir("texto", texto)?;
        if self.estado == EstadoAnalise::Aprovada {
            return Err(ErroModelo::AnaliseAprovada(self.id.clone()));
        }
        if let Some(p) = self
            .perguntas
            .iter()
            .find(|p| p.origem.as_ref() == Some(&origem))
        {
            return Err(ErroModelo::OrigemJaPerguntada {
                origem: origem.descricao(),
                numero: p.numero,
            });
        }
        let evidencias = match &origem {
            OrigemPergunta::AchadoDiagrama { diagrama, achado } => {
                let d = self
                    .diagrama(*diagrama)
                    .ok_or(ErroModelo::ItemDesconhecido {
                        tipo: "diagrama",
                        numero: *diagrama,
                    })?;
                d.achado(achado)
                    .ok_or_else(|| ErroModelo::OrigemDesconhecida(origem.descricao()))?
                    .evidencias
            }
            OrigemPergunta::Aresta { diagrama, de, para } => self
                .diagrama(*diagrama)
                .ok_or(ErroModelo::ItemDesconhecido {
                    tipo: "diagrama",
                    numero: *diagrama,
                })?
                .aresta(de, para)
                .ok_or_else(|| ErroModelo::OrigemDesconhecida(origem.descricao()))?
                .evidencias
                .clone(),
        };
        let numero = proximo(&self.perguntas, |p| p.numero);
        self.perguntas.push(Pergunta {
            numero,
            texto: texto.trim().to_owned(),
            tipo: TipoPergunta::Duvida,
            opcoes: Vec::new(),
            recomendacao: None,
            afirmacao: None,
            estado: EstadoPergunta::Aberta,
            resposta_enviada: false,
            sessao: None,
            registrada_ms: agora_ms,
            origem: Some(origem),
            evidencias,
            destinatario: None,
            informada: None,
            verificacao: None,
        });
        Ok(numero)
    }

    /// Pergunta que saiu do item, se ele já virou pergunta.
    pub fn pergunta_de(&self, origem: &OrigemPergunta) -> Option<&Pergunta> {
        self.perguntas
            .iter()
            .find(|p| p.origem.as_ref() == Some(origem))
    }

    /// Responde ou descarta uma pergunta aberta.
    pub fn decidir_pergunta(
        &mut self,
        numero: u32,
        estado: EstadoPergunta,
    ) -> Result<(), ErroModelo> {
        if let EstadoPergunta::Respondida { resposta } = &estado {
            exigir("resposta", resposta)?;
        }
        let p = self
            .perguntas
            .iter_mut()
            .find(|p| p.numero == numero)
            .ok_or(ErroModelo::ItemDesconhecido {
                tipo: "pergunta",
                numero,
            })?;
        if p.estado != EstadoPergunta::Aberta {
            return Err(ErroModelo::ItemDecidido {
                tipo: "a pergunta",
                numero,
            });
        }
        p.estado = estado;
        Ok(())
    }

    /// Responde uma pergunta aberta com a resposta informada por uma pessoa (a
    /// pauta de perguntas, #123): a pergunta fica respondida, com quem informou,
    /// quando e a fonte. Vale também em análise aprovada, como
    /// [`Analise::decidir_pergunta`]: a resposta não muda o que foi aprovado.
    pub fn responder_pergunta(
        &mut self,
        numero: u32,
        resposta: &str,
        informada: Informacao,
    ) -> Result<(), ErroModelo> {
        exigir("por", &informada.por)?;
        self.decidir_pergunta(
            numero,
            EstadoPergunta::Respondida {
                resposta: resposta.trim().to_owned(),
            },
        )?;
        if let Some(p) = self.perguntas.iter_mut().find(|p| p.numero == numero) {
            p.informada = Some(informada);
        }
        Ok(())
    }

    /// Define (ou tira, com `None`) o destinatário de uma pergunta aberta (#123).
    pub fn definir_destinatario(
        &mut self,
        numero: u32,
        destinatario: Option<Destinatario>,
    ) -> Result<(), ErroModelo> {
        let p = self
            .perguntas
            .iter_mut()
            .find(|p| p.numero == numero)
            .ok_or(ErroModelo::ItemDesconhecido {
                tipo: "pergunta",
                numero,
            })?;
        if p.estado != EstadoPergunta::Aberta {
            return Err(ErroModelo::ItemDecidido {
                tipo: "a pergunta",
                numero,
            });
        }
        p.destinatario = destinatario;
        Ok(())
    }

    /// Marca as respostas das perguntas como enviadas ao agente. Todas precisam
    /// existir e estar respondidas; nada muda se alguma não estiver.
    pub fn marcar_respostas_enviadas(&mut self, numeros: &[u32]) -> Result<(), ErroModelo> {
        for &numero in numeros {
            let p = self.perguntas.iter().find(|p| p.numero == numero).ok_or(
                ErroModelo::ItemDesconhecido {
                    tipo: "pergunta",
                    numero,
                },
            )?;
            if !matches!(p.estado, EstadoPergunta::Respondida { .. }) {
                return Err(ErroModelo::PerguntaSemResposta(numero));
            }
        }
        for p in &mut self.perguntas {
            if numeros.contains(&p.numero) {
                p.resposta_enviada = true;
            }
        }
        Ok(())
    }

    /// Registra uma sugestão de alteração e devolve o número dela.
    pub fn registrar_sugestao(
        &mut self,
        nova: NovaSugestao,
        agora_ms: u64,
    ) -> Result<u32, ErroModelo> {
        exigir("titulo", &nova.titulo)?;
        exigir("trecho_proposto", &nova.trecho_proposto)?;
        exigir("motivo", &nova.motivo)?;
        exigir("impacto", &nova.impacto)?;
        self.aceitar_registro()?;
        let numero = proximo(&self.sugestoes, |s| s.numero);
        self.sugestoes.push(Sugestao {
            numero,
            id: nova.id,
            titulo: nova.titulo.trim().to_owned(),
            arquivo: nova.arquivo,
            trecho_atual: nova.trecho_atual,
            trecho_proposto: nova.trecho_proposto,
            motivo: nova.motivo.trim().to_owned(),
            impacto: nova.impacto.trim().to_owned(),
            exemplo: nova
                .exemplo
                .map(|e| e.trim().to_owned())
                .filter(|e| !e.is_empty()),
            evidencia: nova.evidencia,
            estado: StatusSugestao::Proposta,
            sessao: nova.sessao,
            registrada_ms: agora_ms,
        });
        Ok(numero)
    }

    /// Registra um termo proposto para o glossário e devolve o número dele. O
    /// mesmo termo (pelo nome normalizado) não é proposto duas vezes na análise.
    pub fn registrar_termo(&mut self, novo: NovoTermo, agora_ms: u64) -> Result<u32, ErroModelo> {
        exigir("termo", &novo.termo)?;
        exigir("definicao", &novo.definicao)?;
        let chave = cba_kb::slug(&novo.termo);
        if let Some(t) = self.termos.iter().find(|t| cba_kb::slug(&t.termo) == chave) {
            return Err(ErroModelo::TermoRepetido {
                termo: t.termo.clone(),
                numero: t.numero,
            });
        }
        self.aceitar_registro()?;
        let limpar = |lista: Vec<String>| -> Vec<String> {
            let mut saida: Vec<String> = Vec::new();
            for item in lista.iter().map(|s| s.trim()).filter(|s| !s.is_empty()) {
                if !saida.iter().any(|s| s == item) {
                    saida.push(item.to_owned());
                }
            }
            saida
        };
        let numero = proximo(&self.termos, |t| t.numero);
        self.termos.push(TermoProposto {
            numero,
            termo: novo.termo.trim().to_owned(),
            definicao: novo.definicao.trim().to_owned(),
            definicao_original: None,
            sinonimos: limpar(novo.sinonimos),
            onde_vive: limpar(novo.onde_vive),
            area: novo
                .area
                .map(|a| a.trim().to_owned())
                .filter(|a| !a.is_empty()),
            evidencias: novo.evidencias,
            estado: EstadoTermo::Proposto,
            sessao: novo.sessao,
            registrada_ms: agora_ms,
        });
        Ok(numero)
    }

    /// Aceita ou recusa um termo proposto.
    pub fn decidir_termo(&mut self, numero: u32, estado: EstadoTermo) -> Result<(), ErroModelo> {
        let t = self.termos.iter_mut().find(|t| t.numero == numero).ok_or(
            ErroModelo::ItemDesconhecido {
                tipo: "termo",
                numero,
            },
        )?;
        if t.estado != EstadoTermo::Proposto {
            return Err(ErroModelo::ItemDecidido {
                tipo: "o termo",
                numero,
            });
        }
        t.estado = estado;
        Ok(())
    }

    /// Troca a definição de um termo proposto ou aceito (o recusado não vai ao
    /// glossário), guardando a do agente em [`TermoProposto::definicao_original`] na
    /// primeira edição. Voltar à definição original apaga a marca.
    pub fn editar_termo(&mut self, numero: u32, definicao: &str) -> Result<(), ErroModelo> {
        exigir("definicao", definicao)?;
        if self.estado == EstadoAnalise::Aprovada {
            return Err(ErroModelo::AnaliseAprovada(self.id.clone()));
        }
        let t = self.termos.iter_mut().find(|t| t.numero == numero).ok_or(
            ErroModelo::ItemDesconhecido {
                tipo: "termo",
                numero,
            },
        )?;
        if t.estado == EstadoTermo::Recusado {
            return Err(ErroModelo::ItemDecidido {
                tipo: "o termo",
                numero,
            });
        }
        let definicao = definicao.trim();
        if t.definicao == definicao {
            return Ok(());
        }
        let original = t
            .definicao_original
            .take()
            .unwrap_or_else(|| t.definicao.clone());
        if original != definicao {
            t.definicao_original = Some(original);
        }
        t.definicao = definicao.to_owned();
        Ok(())
    }

    /// Aceita ou recusa uma sugestão proposta.
    pub fn decidir_sugestao(
        &mut self,
        numero: u32,
        estado: StatusSugestao,
    ) -> Result<(), ErroModelo> {
        let s = self
            .sugestoes
            .iter_mut()
            .find(|s| s.numero == numero)
            .ok_or(ErroModelo::ItemDesconhecido {
                tipo: "sugestão",
                numero,
            })?;
        if s.estado != StatusSugestao::Proposta {
            return Err(ErroModelo::ItemDecidido {
                tipo: "a sugestão",
                numero,
            });
        }
        s.estado = estado;
        Ok(())
    }

    /// Marca como a revalidar as evidências que não conferem mais com o código, e
    /// as afirmações que dependem delas. `confere` diz se a evidência ainda vale; o
    /// hash é do intervalo citado, não do arquivo inteiro (veja
    /// `cba_tools::evidencias::hash_das_linhas`). Devolve quantas afirmações mudaram.
    ///
    /// Só marca: não desfaz marca nenhuma (para isso, [`Analise::revalidar`]).
    pub fn marcar_a_revalidar(&mut self, confere: impl Fn(TrechoCitado<'_>) -> bool) -> usize {
        self.revalidar(|e| (!confere(e)).then_some(false))
            .afirmacoes_marcadas
            .len()
    }

    /// Revalidação nos dois sentidos (spec, seção 6.5): `confere` diz se a evidência
    /// ainda vale (`None`: não se sabe, e ela fica como está).
    ///
    /// - Evidência válida que não confere fica a revalidar, e a afirmação que depende
    ///   dela também (o estado anterior fica em [`Afirmacao::antes_de_revalidar`]).
    /// - Evidência a revalidar que volta a conferir fica válida. A afirmação marcada
    ///   pela revalidação volta ao estado anterior quando todas as evidências dela
    ///   conferem de novo; a marcada pelo analista fica como está.
    ///
    /// Vale também para as evidências dos termos, das sugestões e dos achados do
    /// parecer de revisão, e, nos dois sentidos, para os itens de requisito (#169):
    /// o critério de aceite (pelas evidências dos fundamentos), o cenário de teste
    /// (pelas do limite e dos fundamentos) e a tabela de decisão (pelas das condições
    /// e dos fundamentos) ficam a revalidar como a afirmação, com o estado anterior
    /// em [`Revalidacao::antes_de_revalidar`], e voltam a ele quando tudo confere de
    /// novo; a marca do analista ([`Analise::marcar_item_a_revalidar`]) fica.
    pub fn revalidar(&mut self, confere: impl Fn(TrechoCitado<'_>) -> Option<bool>) -> Revalidada {
        let mut r = Revalidada::default();
        // Devolve se a evidência acabou de deixar de conferir.
        let conferir = |e: &mut Evidencia, r: &mut Revalidada| match (
            e.estado,
            confere(TrechoCitado::from(&*e)),
        ) {
            (EstadoEvidencia::Valida, Some(false)) => {
                e.estado = EstadoEvidencia::ARevalidar;
                r.evidencias_marcadas += 1;
                true
            }
            (EstadoEvidencia::ARevalidar, Some(true)) => {
                e.estado = EstadoEvidencia::Valida;
                r.evidencias_restauradas += 1;
                false
            }
            _ => false,
        };
        for a in &mut self.afirmacoes {
            let mut marcou = false;
            for e in &mut a.evidencias {
                marcou |= conferir(e, &mut r);
            }
            let alguma_a_revalidar = a
                .evidencias
                .iter()
                .any(|e| e.estado == EstadoEvidencia::ARevalidar);
            // Só a evidência que mudou agora marca a afirmação: a decisão do analista
            // sobre uma afirmação já marcada é respeitada.
            if marcou && a.estado != EstadoAfirmacao::ARevalidar {
                let antes = std::mem::replace(&mut a.estado, EstadoAfirmacao::ARevalidar);
                a.antes_de_revalidar = Some(antes);
                r.afirmacoes_marcadas.push(a.numero);
            } else if !alguma_a_revalidar
                && a.estado == EstadoAfirmacao::ARevalidar
                && let Some(antes) = a.antes_de_revalidar.take()
            {
                a.estado = antes;
                r.afirmacoes_restauradas.push(a.numero);
            }
        }
        let outras = self
            .termos
            .iter_mut()
            .flat_map(|t| t.evidencias.iter_mut())
            .chain(
                self.sugestoes
                    .iter_mut()
                    .filter_map(|s| s.evidencia.as_mut()),
            )
            .chain(
                self.parecer
                    .iter_mut()
                    .flat_map(|p| p.achados.iter_mut())
                    .flat_map(|a| a.evidencias.iter_mut()),
            );
        for e in outras {
            conferir(e, &mut r);
        }

        // Itens de requisito (#169).
        let a_revalidar =
            |evs: &[Evidencia]| evs.iter().any(|e| e.estado == EstadoEvidencia::ARevalidar);
        for h in &mut self.historias {
            for c in &mut h.criterios {
                let marcou =
                    revalidar_fundamentos(&c.fundamentos, &mut c.revalidacao, &confere, &mut r);
                let alguma = !c.revalidacao.fundamentos_a_revalidar.is_empty();
                let mudanca = c.revalidacao.aplicar(marcou, alguma);
                r.item(
                    ItemRequisito::Criterio {
                        historia: h.id,
                        numero: c.numero,
                    },
                    mudanca,
                );
            }
        }
        for t in &mut self.tabelas {
            let mut marcou = false;
            for e in t.condicoes.iter_mut().flat_map(|c| c.evidencias.iter_mut()) {
                marcou |= conferir(e, &mut r);
            }
            marcou |= revalidar_fundamentos(&t.fundamentos, &mut t.revalidacao, &confere, &mut r);
            let alguma = !t.revalidacao.fundamentos_a_revalidar.is_empty()
                || t.condicoes.iter().any(|c| a_revalidar(&c.evidencias));
            let mudanca = t.revalidacao.aplicar(marcou, alguma);
            r.item(ItemRequisito::Tabela { numero: t.numero }, mudanca);
        }
        for c in &mut self.cenarios {
            let mut marcou = false;
            for e in c.limite.iter_mut().flat_map(|l| l.evidencias.iter_mut()) {
                marcou |= conferir(e, &mut r);
            }
            marcou |= revalidar_fundamentos(&c.fundamentos, &mut c.revalidacao, &confere, &mut r);
            let alguma = !c.revalidacao.fundamentos_a_revalidar.is_empty()
                || c.limite
                    .as_ref()
                    .is_some_and(|l| a_revalidar(&l.evidencias));
            let mudanca = c.revalidacao.aplicar(marcou, alguma);
            r.item(ItemRequisito::Cenario { cenario: c.id }, mudanca);
        }
        r
    }

    /// Marca do analista num critério, cenário ou tabela (#169): `marcar` põe o item
    /// a revalidar (e a revalidação não desfaz); sem `marcar`, tira a marca, seja de
    /// quem for (o analista reviu o item).
    pub fn marcar_item_a_revalidar(
        &mut self,
        item: &ItemRequisito,
        marcar: bool,
    ) -> Result<(), ErroModelo> {
        if self.estado == EstadoAnalise::Aprovada {
            return Err(ErroModelo::AnaliseAprovada(self.id.clone()));
        }
        let marca = match item {
            ItemRequisito::Criterio { historia, numero } => {
                let h = self
                    .historias
                    .iter_mut()
                    .find(|h| h.id == *historia)
                    .ok_or(ErroModelo::HistoriaDesconhecida(*historia))?;
                &mut h
                    .criterios
                    .iter_mut()
                    .find(|c| c.numero == *numero)
                    .ok_or(ErroModelo::ItemDesconhecido {
                        tipo: "critério",
                        numero: *numero,
                    })?
                    .revalidacao
            }
            ItemRequisito::Cenario { cenario } => {
                &mut self
                    .cenarios
                    .iter_mut()
                    .find(|c| c.id == *cenario)
                    .ok_or(ErroModelo::CenarioDesconhecido(*cenario))?
                    .revalidacao
            }
            ItemRequisito::Tabela { numero } => {
                &mut self
                    .tabelas
                    .iter_mut()
                    .find(|t| t.numero == *numero)
                    .ok_or(ErroModelo::ItemDesconhecido {
                        tipo: "tabela de decisão",
                        numero: *numero,
                    })?
                    .revalidacao
            }
        };
        marca.marcar_pelo_analista(marcar);
        Ok(())
    }

    /// Parecer da revisão, criado no primeiro registro; recusa fora do fluxo
    /// `revisar`.
    fn parecer_mut(&mut self) -> Result<&mut Parecer, ErroModelo> {
        if self.fluxo != Fluxo::Revisar {
            return Err(ErroModelo::ForaDaRevisao(self.id.clone()));
        }
        Ok(self.parecer.get_or_insert_with(Parecer::default))
    }

    /// Registra um achado da revisão. Devolve o número dele.
    pub fn registrar_achado(&mut self, novo: NovoAchado, agora_ms: u64) -> Result<u32, ErroModelo> {
        exigir("problema", &novo.problema)?;
        if novo.caracteristica.exige_trecho() {
            exigir("trecho", &novo.trecho)?;
        }
        if novo.caracteristica.exige_evidencia() && novo.evidencias.is_empty() {
            return Err(ErroModelo::AchadoSemEvidencia(novo.caracteristica.rotulo()));
        }
        if self.fluxo != Fluxo::Revisar {
            return Err(ErroModelo::ForaDaRevisao(self.id.clone()));
        }
        self.aceitar_registro()?;
        let parecer = self.parecer_mut()?;
        let numero = proximo(&parecer.achados, |a| a.numero);
        parecer.achados.push(Achado {
            numero,
            caracteristica: novo.caracteristica,
            severidade: novo.severidade,
            trecho: novo.trecho.trim().to_owned(),
            problema: novo.problema,
            reescrita: novo.reescrita.filter(|r| !r.trim().is_empty()),
            regras: novo.regras,
            evidencias: novo.evidencias,
            estado: EstadoAchado::Registrado,
            contestacao: None,
            sessao: novo.sessao,
            registrada_ms: agora_ms,
        });
        Ok(numero)
    }

    /// Decisão do analista sobre um achado: descartar (sai do parecer) ou, com
    /// [`EstadoAchado::Registrado`], desfazer o descarte.
    pub fn decidir_achado(&mut self, numero: u32, estado: EstadoAchado) -> Result<(), ErroModelo> {
        if self.estado == EstadoAnalise::Aprovada {
            return Err(ErroModelo::AnaliseAprovada(self.id.clone()));
        }
        let achado = self
            .parecer_mut()?
            .achados
            .iter_mut()
            .find(|a| a.numero == numero)
            .ok_or(ErroModelo::ItemDesconhecido {
                tipo: "achado",
                numero,
            })?;
        achado.estado = match estado {
            EstadoAchado::Descartado { motivo } => EstadoAchado::Descartado {
                motivo: motivo.filter(|m| !m.trim().is_empty()),
            },
            EstadoAchado::Registrado => EstadoAchado::Registrado,
        };
        Ok(())
    }

    /// Registra a verificação INVEST, um item por critério. Substitui a anterior:
    /// vale a mais recente.
    pub fn registrar_invest(&mut self, itens: Vec<AvaliacaoInvest>) -> Result<(), ErroModelo> {
        for (i, item) in itens.iter().enumerate() {
            exigir("justificativa", &item.justificativa)?;
            if itens[..i].iter().any(|o| o.criterio == item.criterio) {
                return Err(ErroModelo::CriterioRepetido(item.criterio.rotulo()));
            }
        }
        if self.fluxo != Fluxo::Revisar {
            return Err(ErroModelo::ForaDaRevisao(self.id.clone()));
        }
        self.aceitar_registro()?;
        let mut itens = itens;
        itens.sort_by_key(|i| {
            crate::qualidade::CriterioInvest::TODOS
                .iter()
                .position(|c| *c == i.criterio)
        });
        self.parecer_mut()?.invest = itens;
        Ok(())
    }

    /// Registra o veredito da revisão. Vale o mais recente.
    pub fn registrar_veredito(
        &mut self,
        veredito: Veredito,
        justificativa: &str,
        agora_ms: u64,
    ) -> Result<(), ErroModelo> {
        exigir("justificativa", justificativa)?;
        if self.fluxo != Fluxo::Revisar {
            return Err(ErroModelo::ForaDaRevisao(self.id.clone()));
        }
        self.aceitar_registro()?;
        self.parecer_mut()?.veredito = Some(VereditoRegistrado {
            veredito,
            justificativa: justificativa.trim().to_owned(),
            registrada_ms: agora_ms,
        });
        Ok(())
    }

    /// Sessão ativa mais recente, se houver.
    pub fn sessao_ativa(&self) -> Option<&Sessao> {
        self.sessoes
            .iter()
            .filter(|s| s.estado != EstadoSessao::Encerrada)
            .max_by_key(|s| s.inicio_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cba_kb::Serie;

    fn analise() -> Analise {
        Analise::nova(
            Serie::Analise.id(7),
            "faturamento-exemplo",
            Fluxo::Perguntar,
            "Multa por atraso",
            "Como é calculada a multa por atraso?",
            1_000,
        )
    }

    fn evidencia() -> Evidencia {
        Evidencia {
            arquivo: CaminhoRelativo::novo("db/03_pkg_cobranca.sql").unwrap(),
            linhas: Linhas::novo(10, 12).unwrap(),
            trecho: "v_multa := v_valor * 0.02;".into(),
            hash: "abc".into(),
            commit: None,
            estado: EstadoEvidencia::Valida,
        }
    }

    fn afirmacao(confianca: Confianca, evidencias: Vec<Evidencia>) -> NovaAfirmacao {
        NovaAfirmacao {
            secao: "regras".into(),
            texto: "A multa é de 2%.".into(),
            confianca,
            evidencias,
            sessao: None,
        }
    }

    fn contestacao(motivo: &str) -> Contestacao {
        Contestacao {
            origem: crate::conducao::OrigemContestacao::VerificacaoIndependente,
            motivo: motivo.into(),
            evidencias: Vec::new(),
            sessao: Some("s1".into()),
            registrada_ms: 5,
        }
    }

    /// A contestação marca a afirmação a revalidar sem apagar nada; a revalidação
    /// pelo hash não desfaz a marca, a decisão do analista vale e contestar de novo
    /// substitui (#371).
    #[test]
    fn contestar_afirmacao_marca_a_revalidar_sem_apagar() {
        let mut a = analise();
        let n = a
            .registrar_afirmacao(afirmacao(Confianca::Confirmado, vec![evidencia()]), 2)
            .unwrap();
        assert!(
            a.contestar_afirmacao(n, contestacao("  O trecho é de outra regra. "))
                .unwrap()
        );
        let af = &a.afirmacoes[0];
        assert_eq!(af.estado, EstadoAfirmacao::ARevalidar);
        assert_eq!(af.antes_de_revalidar, None);
        assert_eq!(
            af.contestacao.as_ref().unwrap().motivo,
            "O trecho é de outra regra."
        );
        assert_eq!(af.texto, "A multa é de 2%.");
        // Evidências conferem: a marca da contestação fica.
        assert!(!a.revalidar(|_| Some(true)).mudou());
        assert_eq!(a.afirmacoes[0].estado, EstadoAfirmacao::ARevalidar);
        // De novo: substitui, sem duplicar.
        a.contestar_afirmacao(n, contestacao("Outro motivo."))
            .unwrap();
        assert_eq!(
            a.afirmacoes[0].contestacao.as_ref().unwrap().motivo,
            "Outro motivo."
        );
        // Decidida pelo analista: fica no estado dele, com a contestação ao lado.
        a.marcar_afirmacao(n, EstadoAfirmacao::Confirmada).unwrap();
        assert!(!a.contestar_afirmacao(n, contestacao("Terceiro.")).unwrap());
        assert_eq!(a.afirmacoes[0].estado, EstadoAfirmacao::Confirmada);
        assert_eq!(
            a.contestar_afirmacao(n, contestacao(" ")),
            Err(ErroModelo::CampoVazio("motivo"))
        );
        assert!(matches!(
            a.contestar_afirmacao(9, contestacao("x")),
            Err(ErroModelo::ItemDesconhecido { .. })
        ));
        let json = serde_json::to_value(&a).unwrap();
        assert_eq!(
            json["afirmacoes"][0]["contestacao"]["origem"],
            "verificacao-independente"
        );
        // Sem condução nem workflow, o arquivo fica como antes.
        assert!(json.get("conducao").is_none() && json.get("workflow").is_none());
    }

    #[test]
    fn contestar_achado_fica_no_parecer_a_revalidar() {
        let mut a = analise();
        a.fluxo = Fluxo::Revisar;
        let n = a
            .registrar_achado(
                NovoAchado {
                    caracteristica: crate::qualidade::Caracteristica::Ambiguidade,
                    severidade: crate::qualidade::Severidade::Media,
                    trecho: "rápido".into(),
                    problema: "Não diz o tempo.".into(),
                    reescrita: None,
                    regras: Vec::new(),
                    evidencias: Vec::new(),
                    sessao: None,
                },
                2,
            )
            .unwrap();
        a.contestar_achado(n, contestacao("O texto define o tempo adiante."))
            .unwrap();
        let achado = &a.parecer.as_ref().unwrap().achados[0];
        assert!(achado.ativo() && achado.a_revalidar());
        let mut b = analise();
        assert_eq!(
            b.contestar_achado(1, contestacao("x")),
            Err(ErroModelo::ForaDaRevisao(b.id.clone()))
        );
    }

    #[test]
    fn nova_comeca_criada_com_documento_na_pasta_de_analises() {
        let a = analise();
        assert_eq!(a.estado, EstadoAnalise::Criada);
        assert_eq!(a.documento.as_str(), "analises/A-0007.md");
        assert_eq!(a.fluxo.tipo_documento(), TipoDocumento::Pergunta);
        assert_eq!(a.estado.status_documento(), StatusAnalise::Rascunho);
    }

    #[test]
    fn iniciar_poe_em_andamento_sem_reabrir_nem_aprovar() {
        let mut a = analise();
        a.iniciar().unwrap();
        assert_eq!(a.estado, EstadoAnalise::EmAndamento);
        a.iniciar().unwrap();
        assert_eq!(a.estado, EstadoAnalise::EmAndamento);
        a.concluir().unwrap();
        a.iniciar().unwrap();
        assert_eq!(a.estado, EstadoAnalise::Concluida);
        a.aprovar().unwrap();
        assert_eq!(
            a.iniciar(),
            Err(ErroModelo::AnaliseAprovada(Serie::Analise.id(7)))
        );
    }

    #[test]
    fn registro_numera_e_poe_em_andamento() {
        let mut a = analise();
        let n1 = a
            .registrar_afirmacao(afirmacao(Confianca::Confirmado, vec![evidencia()]), 2)
            .unwrap();
        let n2 = a
            .registrar_afirmacao(afirmacao(Confianca::Inferido, vec![]), 3)
            .unwrap();
        assert_eq!((n1, n2), (1, 2));
        assert_eq!(a.estado, EstadoAnalise::EmAndamento);
        let p = a
            .registrar_pergunta("Vale para PJ?", Some(2), None, 4)
            .unwrap();
        assert_eq!(p, 1);
        assert_eq!(
            a.registrar_pergunta("x", Some(9), None, 4),
            Err(ErroModelo::ItemDesconhecido {
                tipo: "afirmação",
                numero: 9
            })
        );
    }

    #[test]
    fn edicao_do_texto_guarda_o_original_e_preserva_as_evidencias() {
        let mut a = analise();
        a.registrar_afirmacao(afirmacao(Confianca::Confirmado, vec![evidencia()]), 2)
            .unwrap();
        a.marcar_afirmacao(1, EstadoAfirmacao::Confirmada).unwrap();
        a.editar_afirmacao(1, "  A multa por atraso é de 2% do valor.  ")
            .unwrap();
        let x = &a.afirmacoes[0];
        assert_eq!(x.texto, "A multa por atraso é de 2% do valor.");
        assert_eq!(x.texto_original.as_deref(), Some("A multa é de 2%."));
        assert_eq!(x.evidencias, vec![evidencia()]);
        assert_eq!(x.estado, EstadoAfirmacao::Confirmada);
        // A segunda edição mantém o texto do agente.
        a.editar_afirmacao(1, "A multa é de 2 por cento.").unwrap();
        assert_eq!(
            a.afirmacoes[0].texto_original.as_deref(),
            Some("A multa é de 2%.")
        );
        // Voltar ao texto do agente apaga a marca.
        a.editar_afirmacao(1, "A multa é de 2%.").unwrap();
        assert_eq!(a.afirmacoes[0].texto_original, None);
        let json = serde_json::to_value(&a.afirmacoes[0]).unwrap();
        assert!(json.get("texto_original").is_none());

        assert_eq!(
            a.editar_afirmacao(1, "  "),
            Err(ErroModelo::CampoVazio("texto"))
        );
        assert!(matches!(
            a.editar_afirmacao(9, "x"),
            Err(ErroModelo::ItemDesconhecido { numero: 9, .. })
        ));
        a.concluir().unwrap();
        a.aprovar().unwrap();
        assert!(matches!(
            a.editar_afirmacao(1, "outro"),
            Err(ErroModelo::AnaliseAprovada(_))
        ));
    }

    #[test]
    fn confirmado_exige_evidencia_e_campos_nao_vazios() {
        let mut a = analise();
        assert_eq!(
            a.registrar_afirmacao(afirmacao(Confianca::Confirmado, vec![]), 2),
            Err(ErroModelo::ConfirmadoSemEvidencia)
        );
        let mut vazia = afirmacao(Confianca::Inferido, vec![]);
        vazia.secao = "  ".into();
        assert_eq!(
            a.registrar_afirmacao(vazia, 2),
            Err(ErroModelo::CampoVazio("secao"))
        );
        // Recusa não muda o estado.
        assert_eq!(a.estado, EstadoAnalise::Criada);
        assert!(a.afirmacoes.is_empty());
    }

    #[test]
    fn ciclo_da_analise() {
        let mut a = analise();
        assert!(matches!(
            a.concluir(),
            Err(ErroModelo::TransicaoDaAnalise { .. })
        ));
        a.iniciar_sessao("s1", Cliente::ClaudeCode, 5).unwrap();
        assert_eq!(a.estado, EstadoAnalise::EmAndamento);
        a.concluir().unwrap();
        assert_eq!(a.estado.status_documento(), StatusAnalise::EmRevisao);
        // Registro depois de concluir reabre a rodada.
        a.registrar_pergunta("Outra?", None, None, 6).unwrap();
        assert_eq!(a.estado, EstadoAnalise::EmAndamento);
        assert!(a.aprovar().is_err());
        a.concluir().unwrap();
        a.aprovar().unwrap();
        assert_eq!(
            a.registrar_pergunta("Mais?", None, None, 7),
            Err(ErroModelo::AnaliseAprovada(a.id.clone()))
        );
        assert!(a.iniciar_sessao("s2", Cliente::ClaudeCode, 8).is_err());
    }

    #[test]
    fn sessoes() {
        let mut a = analise();
        a.iniciar_sessao("s1", Cliente::ClaudeCode, 5).unwrap();
        a.atualizar_sessao("s1", EstadoSessao::AguardandoAnalista, 6)
            .unwrap();
        a.atualizar_sessao("s1", EstadoSessao::Ativa, 7).unwrap();
        a.atualizar_sessao("s1", EstadoSessao::Encerrada, 8)
            .unwrap();
        assert_eq!(a.sessoes[0].fim_ms, Some(8));
        assert!(a.sessao_ativa().is_none());
        assert!(matches!(
            a.atualizar_sessao("s1", EstadoSessao::Ativa, 9),
            Err(ErroModelo::TransicaoDaSessao { .. })
        ));
        assert_eq!(
            a.atualizar_sessao("s9", EstadoSessao::Ativa, 9),
            Err(ErroModelo::SessaoDesconhecida("s9".into()))
        );
        // Retomada reativa a mesma sessão, sem duplicar.
        a.iniciar_sessao("s1", Cliente::Desconhecido, 10).unwrap();
        assert_eq!(a.sessoes.len(), 1);
        assert_eq!(a.sessoes[0].estado, EstadoSessao::Ativa);
        assert_eq!(a.sessoes[0].cliente, Cliente::ClaudeCode);
        assert_eq!(a.sessao_ativa().unwrap().id, "s1");
    }

    #[test]
    fn ligar_sessao_nao_reabre_a_concluida() {
        let mut a = analise();
        a.iniciar_sessao("s1", Cliente::ClaudeCode, 5).unwrap();
        a.concluir().unwrap();
        // A sessão das histórias lê a análise de origem; a retomada religa a conversa.
        a.iniciar_sessao("s2", Cliente::ClaudeCode, 6).unwrap();
        a.iniciar_sessao("s1", Cliente::ClaudeCode, 7).unwrap();
        assert_eq!(a.estado, EstadoAnalise::Concluida);
        // Um registro novo, sim, reabre a rodada.
        a.registrar_pergunta("Outra?", None, None, 8).unwrap();
        assert_eq!(a.estado, EstadoAnalise::EmAndamento);
    }

    #[test]
    fn resposta_da_pauta_fecha_a_pergunta_com_quem_informou() {
        let mut a = analise();
        a.registrar_pergunta("Vale para PJ?", None, None, 3)
            .unwrap();
        a.registrar_pergunta("E para PF?", None, None, 4).unwrap();
        let papel = Destinatario::Papel { papel: "PO".into() };
        a.definir_destinatario(1, Some(papel.clone())).unwrap();
        assert_eq!(a.perguntas[0].destinatario, Some(papel));
        let info = Informacao {
            por: "Maria Silva".into(),
            pessoa: Some("maria-silva".into()),
            em: cba_kb::frontmatter::Data::nova(2026, 11, 17).unwrap(),
            fonte: "e-mail".into(),
        };
        assert_eq!(
            a.responder_pergunta(
                1,
                "Sim",
                Informacao {
                    por: " ".into(),
                    ..info.clone()
                }
            ),
            Err(ErroModelo::CampoVazio("por"))
        );
        a.responder_pergunta(1, " Sim, vale. ", info.clone())
            .unwrap();
        let p = &a.perguntas[0];
        assert_eq!(
            p.estado,
            EstadoPergunta::Respondida {
                resposta: "Sim, vale.".into()
            }
        );
        assert_eq!(p.informada, Some(info.clone()));
        assert!(matches!(
            a.responder_pergunta(1, "de novo", info.clone()),
            Err(ErroModelo::ItemDecidido { .. })
        ));
        assert!(matches!(
            a.definir_destinatario(1, None),
            Err(ErroModelo::ItemDecidido { .. })
        ));
        // Campos novos não aparecem no JSON das perguntas sem eles.
        let json = serde_json::to_value(&a).unwrap();
        assert!(json["perguntas"][1].get("destinatario").is_none());
        assert!(json["perguntas"][1].get("informada").is_none());
        assert_eq!(json["perguntas"][0]["informada"]["por"], "Maria Silva");
    }

    #[test]
    fn decisoes_do_analista() {
        let mut a = analise();
        a.registrar_afirmacao(afirmacao(Confianca::Inferido, vec![]), 2)
            .unwrap();
        assert_eq!(
            a.marcar_afirmacao(
                1,
                EstadoAfirmacao::Incorreta {
                    comentario: " ".into()
                }
            ),
            Err(ErroModelo::CampoVazio("comentario"))
        );
        a.marcar_afirmacao(1, EstadoAfirmacao::Confirmada).unwrap();
        assert!(a.marcar_afirmacao(2, EstadoAfirmacao::Confirmada).is_err());

        a.registrar_pergunta("Vale para PJ?", None, None, 3)
            .unwrap();
        a.decidir_pergunta(
            1,
            EstadoPergunta::Respondida {
                resposta: "Sim".into(),
            },
        )
        .unwrap();
        assert!(matches!(
            a.decidir_pergunta(1, EstadoPergunta::Descartada),
            Err(ErroModelo::ItemDecidido { .. })
        ));

        let nova = NovaSugestao {
            id: None,
            titulo: "Multa de 3%".into(),
            exemplo: None,
            evidencia: None,
            arquivo: CaminhoRelativo::novo("db/03_pkg_cobranca.sql").unwrap(),
            trecho_atual: "0.02".into(),
            trecho_proposto: "0.03".into(),
            motivo: "Nova regra".into(),
            impacto: "Multas maiores".into(),
            sessao: Some("s1".into()),
        };
        assert_eq!(a.registrar_sugestao(nova, 4).unwrap(), 1);
        a.decidir_sugestao(1, StatusSugestao::Aceita).unwrap();
        assert!(a.decidir_sugestao(1, StatusSugestao::Recusada).is_err());
    }

    #[test]
    fn termos_propostos() {
        let mut a = analise();
        let novo = |termo: &str| NovoTermo {
            termo: termo.into(),
            definicao: "Valor cobrado por atraso.".into(),
            sinonimos: vec![" encargo ".into(), "encargo".into(), "".into()],
            onde_vive: vec!["PKG_COBRANCA.FN_CALCULAR_MULTA".into()],
            area: Some(" ".into()),
            evidencias: vec![],
            sessao: None,
        };
        assert_eq!(a.registrar_termo(novo("Multa"), 2).unwrap(), 1);
        assert_eq!(a.termos[0].sinonimos, vec!["encargo".to_owned()]);
        assert_eq!(a.termos[0].area, None);
        assert_eq!(a.estado, EstadoAnalise::EmAndamento);
        assert_eq!(
            a.registrar_termo(novo(" multa "), 3),
            Err(ErroModelo::TermoRepetido {
                termo: "Multa".into(),
                numero: 1
            })
        );
        let mut vazio = novo("Juros");
        vazio.definicao = " ".into();
        assert_eq!(
            a.registrar_termo(vazio, 3),
            Err(ErroModelo::CampoVazio("definicao"))
        );
        a.decidir_termo(1, EstadoTermo::Aceito).unwrap();
        assert!(matches!(
            a.decidir_termo(1, EstadoTermo::Recusado),
            Err(ErroModelo::ItemDecidido { .. })
        ));
    }

    #[test]
    fn edicao_da_definicao_do_termo_guarda_a_original() {
        let mut a = analise();
        let novo = |termo: &str| NovoTermo {
            termo: termo.into(),
            definicao: "Valor cobrado por atraso.".into(),
            sinonimos: vec![],
            onde_vive: vec![],
            area: None,
            evidencias: vec![],
            sessao: None,
        };
        a.registrar_termo(novo("Multa"), 2).unwrap();
        a.registrar_termo(novo("Juros"), 2).unwrap();
        a.editar_termo(1, "  Valor cobrado sobre a parcela paga com atraso.  ")
            .unwrap();
        assert_eq!(
            a.termos[0].definicao,
            "Valor cobrado sobre a parcela paga com atraso."
        );
        assert_eq!(
            a.termos[0].definicao_original.as_deref(),
            Some("Valor cobrado por atraso.")
        );
        // Aceito, ainda pode ser editado; a segunda edição mantém a do agente.
        a.decidir_termo(1, EstadoTermo::Aceito).unwrap();
        a.editar_termo(1, "Valor cobrado por pagar depois do vencimento.")
            .unwrap();
        assert_eq!(
            a.termos[0].definicao_original.as_deref(),
            Some("Valor cobrado por atraso.")
        );
        // Voltar à definição do agente apaga a marca.
        a.editar_termo(1, "Valor cobrado por atraso.").unwrap();
        assert_eq!(a.termos[0].definicao_original, None);
        let json = serde_json::to_value(&a.termos[0]).unwrap();
        assert!(json.get("definicao_original").is_none());

        assert_eq!(
            a.editar_termo(1, " "),
            Err(ErroModelo::CampoVazio("definicao"))
        );
        a.decidir_termo(2, EstadoTermo::Recusado).unwrap();
        assert!(matches!(
            a.editar_termo(2, "Outra."),
            Err(ErroModelo::ItemDecidido { .. })
        ));
        assert!(matches!(
            a.editar_termo(9, "Outra."),
            Err(ErroModelo::ItemDesconhecido { .. })
        ));
    }

    #[test]
    fn hash_diferente_marca_a_revalidar() {
        let mut a = analise();
        a.registrar_afirmacao(afirmacao(Confianca::Confirmado, vec![evidencia()]), 2)
            .unwrap();
        assert_eq!(a.marcar_a_revalidar(|e| e.hash == "abc"), 0);
        assert_eq!(a.marcar_a_revalidar(|e| e.hash == "def"), 1);
        // Já marcada: não conta de novo.
        assert_eq!(a.marcar_a_revalidar(|e| e.hash == "def"), 0);
        // Só marca: conferir de novo não desfaz.
        assert_eq!(a.marcar_a_revalidar(|_| true), 0);
        assert_eq!(a.afirmacoes[0].estado, EstadoAfirmacao::ARevalidar);
        assert_eq!(
            a.afirmacoes[0].evidencias[0].estado,
            EstadoEvidencia::ARevalidar
        );
    }

    #[test]
    fn revalidar_desfaz_a_marca_e_devolve_o_estado_anterior() {
        let mut a = analise();
        a.registrar_afirmacao(afirmacao(Confianca::Confirmado, vec![evidencia()]), 2)
            .unwrap();
        a.marcar_afirmacao(1, EstadoAfirmacao::Confirmada).unwrap();
        let r = a.revalidar(|_| Some(false));
        assert_eq!(r.afirmacoes_marcadas, [1]);
        assert_eq!(r.evidencias_marcadas, 1);
        assert_eq!(a.afirmacoes[0].estado, EstadoAfirmacao::ARevalidar);
        let json = serde_json::to_value(&a).unwrap();
        assert_eq!(
            json["afirmacoes"][0]["antes_de_revalidar"]["estado"],
            "confirmada"
        );
        let volta: Analise = serde_json::from_value(json).unwrap();
        assert_eq!(volta, a);
        // Sem saber se confere: nada muda.
        assert!(!a.revalidar(|_| None).mudou());
        let r = a.revalidar(|_| Some(true));
        assert_eq!(r.afirmacoes_restauradas, [1]);
        assert_eq!(r.evidencias_restauradas, 1);
        assert_eq!(a.afirmacoes[0].estado, EstadoAfirmacao::Confirmada);
        assert_eq!(a.afirmacoes[0].antes_de_revalidar, None);
        assert_eq!(
            a.afirmacoes[0].evidencias[0].estado,
            EstadoEvidencia::Valida
        );
    }

    #[test]
    fn marca_do_analista_nao_e_desfeita_pela_revalidacao() {
        let mut a = analise();
        a.registrar_afirmacao(afirmacao(Confianca::Confirmado, vec![evidencia()]), 2)
            .unwrap();
        a.marcar_afirmacao(1, EstadoAfirmacao::ARevalidar).unwrap();
        assert!(!a.revalidar(|_| Some(true)).mudou());
        assert_eq!(a.afirmacoes[0].estado, EstadoAfirmacao::ARevalidar);
        // A decisão do analista depois da marca automática apaga o estado anterior.
        let mut b = analise();
        b.registrar_afirmacao(afirmacao(Confianca::Confirmado, vec![evidencia()]), 2)
            .unwrap();
        b.revalidar(|_| Some(false));
        b.marcar_afirmacao(1, EstadoAfirmacao::Aprofundar { pedido: None })
            .unwrap();
        b.revalidar(|_| Some(true));
        assert_eq!(
            b.afirmacoes[0].estado,
            EstadoAfirmacao::Aprofundar { pedido: None }
        );
    }

    #[test]
    fn respostas_enviadas_ficam_marcadas() {
        let mut a = analise();
        a.registrar_pergunta("Vale para órgão público?", None, None, 1)
            .unwrap();
        a.registrar_pergunta("E para pessoa física?", None, None, 2)
            .unwrap();
        a.decidir_pergunta(
            1,
            EstadoPergunta::Respondida {
                resposta: "Sim.".into(),
            },
        )
        .unwrap();
        // Uma sem resposta recusa o lote inteiro.
        assert_eq!(
            a.marcar_respostas_enviadas(&[1, 2]),
            Err(ErroModelo::PerguntaSemResposta(2))
        );
        assert!(!a.perguntas[0].resposta_enviada);
        assert!(matches!(
            a.marcar_respostas_enviadas(&[9]),
            Err(ErroModelo::ItemDesconhecido { numero: 9, .. })
        ));
        a.marcar_respostas_enviadas(&[1]).unwrap();
        assert!(a.perguntas[0].resposta_enviada);
        let json = serde_json::to_value(&a).unwrap();
        assert_eq!(json["perguntas"][0]["resposta_enviada"], true);
        assert!(json["perguntas"][1].get("resposta_enviada").is_none());
    }

    #[test]
    fn aprofundamento_guarda_o_pedido_do_analista() {
        let mut a = analise();
        a.registrar_afirmacao(afirmacao(Confianca::Confirmado, vec![evidencia()]), 2)
            .unwrap();
        a.marcar_afirmacao(
            1,
            EstadoAfirmacao::Aprofundar {
                pedido: Some("  Quais perfis podem consultar?  ".into()),
            },
        )
        .unwrap();
        assert_eq!(
            a.afirmacoes[0].estado,
            EstadoAfirmacao::Aprofundar {
                pedido: Some("Quais perfis podem consultar?".into())
            }
        );
        let json = serde_json::to_value(&a).unwrap();
        assert_eq!(json["afirmacoes"][0]["estado"], "aprofundar");
        assert_eq!(
            json["afirmacoes"][0]["pedido"],
            "Quais perfis podem consultar?"
        );
        // Em branco vira nenhum; o estado antigo, sem pedido, continua lido.
        a.marcar_afirmacao(
            1,
            EstadoAfirmacao::Aprofundar {
                pedido: Some(" ".into()),
            },
        )
        .unwrap();
        assert_eq!(
            a.afirmacoes[0].estado,
            EstadoAfirmacao::Aprofundar { pedido: None }
        );
        let antigo: EstadoAfirmacao =
            serde_json::from_value(serde_json::json!({"estado": "aprofundar"})).unwrap();
        assert_eq!(antigo, EstadoAfirmacao::Aprofundar { pedido: None });
    }

    #[test]
    fn json_ida_e_volta_com_estados_legiveis() {
        let mut a = analise();
        a.registrar_afirmacao(afirmacao(Confianca::AConfirmar, vec![evidencia()]), 2)
            .unwrap();
        a.marcar_afirmacao(
            1,
            EstadoAfirmacao::Incorreta {
                comentario: "É 3%".into(),
            },
        )
        .unwrap();
        let json = serde_json::to_value(&a).unwrap();
        assert_eq!(json["id"], "A-0007");
        assert_eq!(json["estado"], "em-andamento");
        assert_eq!(json["afirmacoes"][0]["confianca"], "a_confirmar");
        assert_eq!(json["afirmacoes"][0]["estado"], "incorreta");
        assert_eq!(json["afirmacoes"][0]["comentario"], "É 3%");
        assert_eq!(json["afirmacoes"][0]["evidencias"][0]["linhas"], "10-12");
        let volta: Analise = serde_json::from_value(json).unwrap();
        assert_eq!(volta, a);
    }

    fn opcao(texto: &str, efeito: &str) -> OpcaoDecisao {
        OpcaoDecisao {
            texto: texto.into(),
            efeito: efeito.into(),
        }
    }

    #[test]
    fn decisao_para_o_negocio_com_opcoes() {
        let mut a = analise();
        a.registrar_afirmacao(afirmacao(Confianca::Confirmado, vec![evidencia()]), 1)
            .unwrap();
        // Uma opção só não é decisão; cinco é demais; opção sem efeito, recusada.
        for opcoes in [
            vec![opcao("Manter", "nada muda")],
            vec![opcao("a", "1"); 5],
            vec![opcao("Manter", "nada muda"), opcao("Revogar", " ")],
        ] {
            assert!(
                a.registrar_decisao(
                    "Vale?",
                    NovaDecisao {
                        opcoes,
                        recomendacao: None,
                    },
                    None,
                    None,
                    2,
                )
                .is_err()
            );
        }
        assert!(a.perguntas.is_empty());
        let n = a
            .registrar_decisao(
                " A regra da DEM-12 continua valendo? ",
                NovaDecisao {
                    opcoes: vec![
                        opcao(
                            "Manter a regra",
                            "a fatura com pagamento parcial segue sem cancelamento",
                        ),
                        opcao(
                            "Revogar a regra",
                            "revoga a regra da DEM-12; decidir o destino do valor pago",
                        ),
                    ],
                    recomendacao: Some("  ".into()),
                },
                Some(1),
                None,
                3,
            )
            .unwrap();
        assert_eq!(n, 1);
        let d = &a.perguntas[0];
        assert!(d.e_decisao());
        assert_eq!(d.texto, "A regra da DEM-12 continua valendo?");
        assert_eq!(d.opcoes.len(), 2);
        assert_eq!(d.recomendacao, None);
        assert_eq!(d.afirmacao, Some(1));
        // A dúvida continua na mesma numeração.
        assert_eq!(a.registrar_pergunta("Qual o volume?", None, None, 4), Ok(2));
        assert!(!a.perguntas[1].e_decisao());

        let json = serde_json::to_value(&a).unwrap();
        assert_eq!(json["perguntas"][0]["tipo"], "decisao");
        assert_eq!(
            json["perguntas"][0]["opcoes"][1]["texto"],
            "Revogar a regra"
        );
        // A dúvida grava como antes: sem tipo e sem opções.
        assert!(json["perguntas"][1].get("tipo").is_none());
        assert!(json["perguntas"][1].get("opcoes").is_none());
        let volta: Analise = serde_json::from_value(json).unwrap();
        assert_eq!(volta, a);
    }

    #[test]
    fn pergunta_gravada_antes_das_decisoes_le_como_duvida() {
        let p: Pergunta = serde_json::from_value(serde_json::json!({
            "numero": 1,
            "texto": "Qual o volume?",
            "afirmacao": null,
            "estado": "aberta",
            "sessao": null,
            "registrada_ms": 1
        }))
        .unwrap();
        assert_eq!(p.tipo, TipoPergunta::Duvida);
        assert!(p.opcoes.is_empty());
        assert!(!p.e_decisao());
    }

    #[test]
    fn virar_pergunta_de_achado_do_diagrama() {
        use crate::diagramas::{No, NovoDiagrama, PapelNo, TipoDiagrama};
        let mut a = analise();
        let no = |chave: &str, papel: PapelNo, evidencias: Vec<Evidencia>| No {
            chave: chave.into(),
            rotulo: chave.into(),
            papel,
            descricao: None,
            evidencias,
            raia: None,
            entidade: None,
        };
        a.registrar_diagrama(
            NovoDiagrama {
                tipo: TipoDiagrama::Estados,
                titulo: "Ciclo".into(),
                secao: "regras".into(),
                nos: vec![
                    no("ABERTA", PapelNo::Inicio, vec![]),
                    no("PROTESTADA", PapelNo::Etapa, vec![evidencia()]),
                ],
                arestas: vec![],
                sessao: None,
            },
            None,
            2,
        )
        .unwrap();
        a.concluir().unwrap();
        let origem = OrigemPergunta::AchadoDiagrama {
            diagrama: 1,
            achado: "inalcancavel:PROTESTADA".into(),
        };
        let n = a
            .virar_pergunta(" Ainda existe protesto? ", origem.clone(), 3)
            .unwrap();
        // Não reabre a análise.
        assert_eq!(a.estado, EstadoAnalise::Concluida);
        let p = &a.perguntas[0];
        assert_eq!((p.numero, p.texto.as_str()), (n, "Ainda existe protesto?"));
        assert_eq!(p.origem.as_ref(), Some(&origem));
        assert_eq!(p.evidencias, vec![evidencia()]);
        let erro = a.virar_pergunta("de novo", origem, 4).unwrap_err();
        assert!(erro.to_string().contains("já virou a pergunta 1"), "{erro}");
        let erro = a
            .virar_pergunta(
                "x",
                OrigemPergunta::AchadoDiagrama {
                    diagrama: 1,
                    achado: "sem-saida:ABERTA".into(),
                },
                4,
            )
            .unwrap_err();
        assert!(erro.to_string().contains("não existe mais"), "{erro}");
        assert!(
            a.virar_pergunta(
                " ",
                OrigemPergunta::AchadoDiagrama {
                    diagrama: 1,
                    achado: "y".into()
                },
                4
            )
            .is_err()
        );
    }
}
