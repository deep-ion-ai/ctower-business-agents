//! Assistente de configuração (#498): o terminal embutido com o Claude Code, sem
//! projeto, para o agente configurar o app pelo `cba admin` enquanto o analista só
//! conversa.
//!
//! A cada abertura, o app recria a pasta de trabalho
//! ([`DiretorioDados::assistente_configuracao`]), fora das pastas dos projetos, com:
//!
//! - `CLAUDE.md`: as regras fixas do assistente ([`instrucoes`]): usar só o
//!   `cba admin` (descobrir os comandos por `esquema --json`), conferir com
//!   `situacao` e `saude` antes e depois, explicar cada alteração antes de fazer,
//!   nunca editar arquivos de configuração à mão e nunca pedir token ou senha na
//!   conversa;
//! - `.claude/settings.local.json` ([`configuracao_local`]): `allow` para os
//!   comandos de leitura do `cba admin` ([`ACOES_DE_LEITURA`], de cada grupo do
//!   registro), e `deny` da edição do diretório de dados. Os demais comandos
//!   `cba admin` pedem a aprovação do analista no Claude Code.
//!
//! O caminho do `cba` nas instruções e nas regras é o do executável do app
//! (`current_exe`): funciona sem o `cba` no PATH. Como a pasta fica fora dos
//! projetos, o receptor de hooks não nega o `cba admin` nela (veja
//! [`cba_session::hooks`]).
//!
//! A primeira mensagem é o prompt editável ([`cba_tools::assistente`]), com a
//! situação do app ([`crate::admin::texto_da_situacao`]) e o motivo da abertura.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use cba_core::config::Config;
use cba_core::dados::DiretorioDados;
use cba_kb::Base;
use cba_session::clientes::{self, Ambiente, AmbienteReal, Passo, Plataforma};
use cba_session::preparo::protecao::regra_de_protecao;
use cba_session::terminal::{
    self, ErroAbertura, Evento, PedidoClaude, RelatorioErro, Retomada, Tamanho,
};
use cba_tools::assistente::{self, Motivo};
use serde::Serialize;
use serde_json::json;
use tauri::State;
use tauri::ipc::Channel;

use crate::admin::{Credencial, GRUPOS, Grupo};
use crate::primeiro_uso::{self, ClientePreferido};
use crate::terminal::Estado;

/// Ações do `cba admin` que só leem: liberadas sem a aprovação do analista.
pub const ACOES_DE_LEITURA: &[&str] = &[
    "listar", "mostrar", "situacao", "saude", "testar", "esquema", "tipos", "hosts",
];

/// O executável como vai nos comandos de shell: barras normais (o Claude Code usa
/// o Git Bash no Windows) e entre aspas se tiver espaço.
pub fn comando_cba(exe: &Path) -> String {
    let texto = exe.to_string_lossy().replace('\\', "/");
    if texto.chars().any(char::is_whitespace) {
        format!("\"{texto}\"")
    } else {
        texto
    }
}

/// Os comandos de leitura do `cba admin`: `esquema` e, de cada grupo, as ações de
/// [`ACOES_DE_LEITURA`] que não recebem segredo nem são destrutivas.
pub fn comandos_de_leitura(cba: &str, grupos: &[Grupo]) -> Vec<String> {
    let mut lista = vec![format!("{cba} admin esquema")];
    for g in grupos {
        for a in g.acoes {
            if ACOES_DE_LEITURA.contains(&a.nome)
                && a.credencial == Credencial::Nenhuma
                && !a.destrutiva
            {
                lista.push(format!("{cba} admin {} {}", g.nome, a.nome));
            }
        }
    }
    lista
}

/// O `.claude/settings.local.json` da pasta do assistente.
pub fn configuracao_local(
    cba: &str,
    grupos: &[Grupo],
    dados: &Path,
    plataforma: Plataforma,
) -> serde_json::Value {
    let allow: Vec<String> = comandos_de_leitura(cba, grupos)
        .into_iter()
        .map(|c| format!("Bash({c}:*)"))
        .collect();
    json!({
        "permissions": {
            "allow": allow,
            "deny": [regra_de_protecao(dados, plataforma)],
        }
    })
}

/// O `CLAUDE.md` da pasta do assistente: as regras fixas, que valem mesmo que o
/// prompt editável mude.
pub fn instrucoes(cba: &str) -> String {
    format!(
        r#"# Assistente de configuração do Ctower Business Agents

Você configura o app Ctower Business Agents para o analista, que só conversa com você. Responda em português do Brasil, em linguagem simples.

## Como trabalhar

- Use **só** o `cba admin`, sempre pelo caminho completo do executável do app:

  ```
  {cba} admin <grupo> <ação> [opções] --json
  ```

- Descubra os grupos, as ações e as opções por `{cba} admin esquema --json` (e `--help` de cada ação). Não invente comandos nem opções.
- **Antes e depois** de alterar, confira com `{cba} admin app situacao --json` e, quando houver projeto, `{cba} admin projeto saude <projeto> --json`. Diga ao analista o que mudou.
- **Explique cada alteração antes de fazê-la**: o que vai mudar e por quê. Faça uma por vez. O Claude Code pede a aprovação do analista para os comandos que alteram; os de leitura rodam direto.
- Onde houver `--simular`, mostre a prévia antes. Ações destrutivas exigem `--confirmar`: só use depois que o analista concordar explicitamente.
- **Nunca edite à mão** arquivos de configuração do app (diretório de dados, `config.json`, cadastros), nem arquivos da base. Se o `cba admin` não faz o que é preciso, diga ao analista qual tela do app resolve.
- Se um comando falhar, leia a mensagem e a orientação do JSON de erro e explique ao analista em uma ou duas frases.

## Segredos

- **Nunca peça nem aceite token, senha ou chave na conversa**, e nunca os escreva num comando (nem em `echo`, variável ou arquivo). Se o analista colar um, diga que não vai usá-lo e oriente a trocar a credencial.
- Quando faltar uma credencial, diga ao analista onde informá-la:
  - no app: a tela **Configurações › Conexões** (conexões de banco, rastreador e documentação) ou **Configurações › Acessos** (tokens dos hosts de código);
  - ou no próprio terminal dele, fora desta conversa, com o comando `cba admin … --credencial-stdin` que você entregar pronto (o valor é digitado lá, nunca aqui).
- Depois, confira com o `testar` correspondente (`{cba} admin conexao testar …` ou `{cba} admin acesso testar …`).

## Ao terminar

Resuma o que foi configurado, o que ficou pendente e o próximo passo no app (por exemplo, abrir a primeira análise).
"#
    )
}

/// Recria a pasta do assistente: `CLAUDE.md` e `.claude/settings.local.json`.
pub fn preparar_pasta(
    dados: &DiretorioDados,
    exe: &Path,
    plataforma: Plataforma,
) -> Result<PathBuf, String> {
    let pasta = dados.assistente_configuracao();
    let local = pasta.join(".claude");
    fs::create_dir_all(&local)
        .map_err(|e| format!("não foi possível criar {}: {e}", local.display()))?;
    let cba = comando_cba(exe);
    let gravar = |caminho: PathBuf, texto: String| {
        cba_kb::arquivo::gravar(&caminho, texto.as_bytes())
            .map_err(|e| format!("não foi possível gravar {}: {e}", caminho.display()))
    };
    gravar(pasta.join("CLAUDE.md"), instrucoes(&cba))?;
    let config = configuracao_local(&cba, GRUPOS, dados.raiz(), plataforma);
    gravar(
        local.join("settings.local.json"),
        serde_json::to_string_pretty(&config).expect("JSON montado aqui") + "\n",
    )?;
    Ok(pasta)
}

/// O prompt inicial, com o texto da base quando ela existe. Os avisos do texto
/// editado vão para o log, sem o conteúdo.
pub fn montar_prompt(dados: &DiretorioDados, motivo: &Motivo) -> Result<String, String> {
    let situacao = crate::admin::texto_da_situacao(dados)?;
    let base = Config::ler(dados)
        .ok()
        .and_then(|c| c.base().map(Path::to_path_buf))
        .filter(|b| b.is_dir())
        .and_then(|b| Base::abrir(b).ok());
    let (texto, avisos) = assistente::prompt(base.as_ref(), motivo, &situacao);
    for aviso in &avisos {
        tracing::warn!(%aviso, "prompt do assistente de configuração com problema");
    }
    Ok(texto)
}

/// Se o assistente pode abrir, para os botões da interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Disponibilidade {
    pub disponivel: bool,
    /// Por que não, em linguagem do analista.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motivo: Option<String>,
    /// Passo a passo oficial para instalar o Claude Code, quando é o que falta.
    pub orientacao: Vec<Passo>,
}

/// O assistente precisa do Claude Code: com o Claude Desktop como cliente, ou
/// sem o `claude` instalado, fica indisponível.
pub fn disponibilidade(
    cliente: Option<ClientePreferido>,
    ambiente: &dyn Ambiente,
) -> Disponibilidade {
    if cliente == Some(ClientePreferido::ClaudeDesktop) {
        return Disponibilidade {
            disponivel: false,
            motivo: Some(
                "O assistente de configuração roda no Claude Code, no terminal do app, e o \
                 cliente escolhido é o Claude Desktop. Para usá-lo, escolha o Claude Code em \
                 Configurações › Assistente de IA."
                    .into(),
            ),
            orientacao: Vec::new(),
        };
    }
    if clientes::localizar_claude(ambiente).is_none() {
        return Disponibilidade {
            disponivel: false,
            motivo: Some(
                "O assistente de configuração precisa do Claude Code, que não foi encontrado \
                 neste computador."
                    .into(),
            ),
            orientacao: clientes::orientacao::claude_code_instalar(ambiente.plataforma()),
        };
    }
    Disponibilidade {
        disponivel: true,
        motivo: None,
        orientacao: Vec::new(),
    }
}

async fn bloqueante<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| format!("falha interna do assistente: {e}"))
}

fn dados() -> Result<DiretorioDados, String> {
    DiretorioDados::padrao().map_err(|e| format!("diretório de dados do app inacessível: {e}"))
}

#[tauri::command]
pub async fn disponibilidade_assistente() -> Result<Disponibilidade, String> {
    let dados = dados()?;
    bloqueante(move || {
        let cliente = primeiro_uso::situacao(&dados)?.cliente;
        Ok(disponibilidade(cliente, &AmbienteReal))
    })
    .await?
}

/// O pedido ao `claude`: numa conversa nova, o prompt do assistente é a primeira
/// mensagem; ao continuar ou retomar uma conversa, nada é enviado.
pub fn pedido_do_assistente(
    pedido: Option<PedidoClaude>,
    prompt: impl FnOnce() -> Result<String, String>,
) -> Result<PedidoClaude, String> {
    let mut pedido = pedido.unwrap_or_default();
    pedido.prompt_inicial = match pedido.retomada {
        Retomada::Nova => Some(prompt()?),
        _ => None,
    };
    Ok(pedido)
}

/// Abre o assistente de configuração num terminal novo: recria a pasta, monta o
/// prompt e inicia o `claude` nela. A saída e o fim chegam por `canal`.
#[tauri::command]
pub async fn abrir_assistente_configuracao(
    sessoes: State<'_, Estado>,
    motivo: Motivo,
    pedido: Option<PedidoClaude>,
    tamanho: Tamanho,
    canal: Channel<Evento>,
) -> Result<u64, RelatorioErro> {
    let falha = |mensagem: String| ErroAbertura::Falha { mensagem }.relatorio();
    let dados = dados().map_err(falha)?;
    let sessoes = Arc::clone(&sessoes);
    bloqueante(move || {
        let ambiente = AmbienteReal;
        // Sem o Claude Code instalado, o lançamento recusa com o passo a passo.
        let cliente = primeiro_uso::situacao(&dados).map_err(falha)?.cliente;
        if cliente == Some(ClientePreferido::ClaudeDesktop) {
            let d = disponibilidade(cliente, &ambiente);
            return Err(falha(d.motivo.unwrap_or_default()));
        }
        let exe = std::env::current_exe()
            .map_err(|e| falha(format!("caminho do executável do app: {e}")))?;
        let pasta = preparar_pasta(&dados, &exe, ambiente.plataforma()).map_err(falha)?;
        let pedido =
            pedido_do_assistente(pedido, || montar_prompt(&dados, &motivo)).map_err(falha)?;
        let lancamento = terminal::lancamento_na_pasta(&pasta, &pedido, &ambiente)
            .map_err(ErroAbertura::relatorio)?;
        sessoes
            .abrir(lancamento.comando, tamanho, move |evento| {
                // A janela pode ter sido fechada; não há o que fazer com o erro.
                let _ = canal.send(evento);
            })
            .map_err(|e| falha(e.to_string()))
    })
    .await
    .map_err(falha)?
}

#[cfg(test)]
#[path = "assistente_testes.rs"]
mod tests;
