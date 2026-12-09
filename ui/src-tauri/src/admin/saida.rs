//! O contrato de saída do `cba admin` (#493): o resultado de uma ação, os
//! códigos de erro e a escrita em texto ou em JSON.
//!
//! - Texto (padrão): o resumo legível no stdout; o erro, com `erro: `, no stderr.
//! - `--json`: um objeto só por execução no stdout, `{"ok": true, "dados": …}` ou
//!   `{"ok": false, "erro": {"codigo": "nao_encontrado", "mensagem": "…"}}`.
//! - Avisos vão sempre para o stderr, nos dois modos.
//!
//! Todo texto que sai passa pelo mascaramento central (#436): um segredo
//! conhecido do processo (o lido por `--credencial-stdin`, por exemplo) vira
//! `***` mesmo que uma mensagem o repita por engano.

use std::io::{self, Write};

use cba_repos::providers::mascara;
use serde::Serialize;
use serde_json::{Value, json};

/// Tipo do erro, que decide o código de saída. Nunca há código 2: para o Claude
/// Code, o código 2 de um hook bloqueia a ação.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Codigo {
    /// Argumentos errados: grupo, ação ou opção desconhecida, opção faltando.
    Uso,
    /// Argumentos bem formados, mas o valor não serve (endereço inválido, nome
    /// vazio).
    Validacao,
    /// Ação destrutiva sem `--confirmar`; a mensagem diz o que seria feito.
    ConfirmacaoNecessaria,
    /// O que foi pedido não existe (conexão, projeto).
    NaoEncontrado,
    /// Em uso, alterado por outro processo, já existe.
    Conflito,
    /// Falha fora do comando: rede, chaveiro, CLI do provider, disco, arquivo
    /// de configuração ilegível.
    FalhaExterna,
}

impl Codigo {
    pub const TODOS: [Codigo; 6] = [
        Codigo::Uso,
        Codigo::Validacao,
        Codigo::ConfirmacaoNecessaria,
        Codigo::NaoEncontrado,
        Codigo::Conflito,
        Codigo::FalhaExterna,
    ];

    /// Código de saída do processo.
    pub fn saida(self) -> i32 {
        match self {
            Codigo::Uso | Codigo::Validacao | Codigo::ConfirmacaoNecessaria => 1,
            Codigo::NaoEncontrado => 3,
            Codigo::Conflito => 4,
            Codigo::FalhaExterna => 5,
        }
    }

    /// Nome no JSON (`nao_encontrado`).
    pub fn nome(self) -> &'static str {
        match self {
            Codigo::Uso => "uso",
            Codigo::Validacao => "validacao",
            Codigo::ConfirmacaoNecessaria => "confirmacao_necessaria",
            Codigo::NaoEncontrado => "nao_encontrado",
            Codigo::Conflito => "conflito",
            Codigo::FalhaExterna => "falha_externa",
        }
    }
}

/// Códigos de saída e quando cada um acontece (ajuda e esquema).
pub const CODIGOS_DE_SAIDA: &[(i32, &str)] = &[
    (0, "sucesso"),
    (
        1,
        "erro de uso ou validação, ou ação destrutiva sem --confirmar",
    ),
    (3, "não encontrado"),
    (
        4,
        "conflito (em uso, alterado por outro processo, já existe)",
    ),
    (
        5,
        "falha externa (rede, chaveiro, CLI do provider, disco ou configuração ilegível)",
    ),
];

/// Erro de uma ação.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErroAdmin {
    pub codigo: Codigo,
    pub mensagem: String,
    /// Dados estruturados que acompanham o erro (`erro.detalhes` no JSON), para
    /// o agente agir sem interpretar a mensagem: os passos de um teste que
    /// falhou, os projetos que usam uma conexão.
    pub detalhes: Option<Value>,
}

impl ErroAdmin {
    pub fn novo(codigo: Codigo, mensagem: impl Into<String>) -> Self {
        Self {
            codigo,
            mensagem: mensagem.into(),
            detalhes: None,
        }
    }

    /// Acrescenta os dados estruturados do erro (`erro.detalhes`).
    pub fn com_detalhes(mut self, detalhes: impl Serialize) -> Self {
        self.detalhes = serde_json::to_value(detalhes).ok();
        self
    }

    pub fn uso(mensagem: impl Into<String>) -> Self {
        Self::novo(Codigo::Uso, mensagem)
    }
    pub fn validacao(mensagem: impl Into<String>) -> Self {
        Self::novo(Codigo::Validacao, mensagem)
    }
    pub fn nao_encontrado(mensagem: impl Into<String>) -> Self {
        Self::novo(Codigo::NaoEncontrado, mensagem)
    }
    pub fn conflito(mensagem: impl Into<String>) -> Self {
        Self::novo(Codigo::Conflito, mensagem)
    }
    pub fn falha_externa(mensagem: impl Into<String>) -> Self {
        Self::novo(Codigo::FalhaExterna, mensagem)
    }
}

impl From<io::Error> for ErroAdmin {
    fn from(e: io::Error) -> Self {
        Self::falha_externa(e.to_string())
    }
}

/// Resultado de uma ação bem-sucedida.
#[derive(Debug, Clone, PartialEq)]
pub struct Saida {
    /// O que vai em `dados` no JSON.
    pub dados: Value,
    /// O resumo legível, em pt-BR (pode ser vazio).
    pub texto: String,
    /// Avisos para o stderr.
    pub avisos: Vec<String>,
}

impl Saida {
    /// `dados` serializado para o JSON e o `texto` do modo legível.
    pub fn nova(dados: impl Serialize, texto: impl Into<String>) -> Self {
        Self {
            dados: serde_json::to_value(dados).unwrap_or(Value::Null),
            texto: texto.into(),
            avisos: Vec::new(),
        }
    }

    pub fn com_aviso(mut self, aviso: impl Into<String>) -> Self {
        self.avisos.push(aviso.into());
        self
    }
}

/// O que uma ação devolve.
pub type Resultado = Result<Saida, ErroAdmin>;

/// Troca os segredos conhecidos em cada texto do valor.
fn mascarar_valor(v: &mut Value) {
    match v {
        Value::String(s) => *s = mascara::mascarar(s),
        Value::Array(a) => a.iter_mut().for_each(mascarar_valor),
        Value::Object(o) => o.values_mut().for_each(mascarar_valor),
        _ => {}
    }
}

/// O JSON da saída (`{ok, dados}` ou `{ok, erro}`), já mascarado.
pub fn json_do_resultado(resultado: &Resultado) -> Value {
    let mut v = match resultado {
        Ok(s) => json!({"ok": true, "dados": s.dados}),
        Err(e) => {
            let mut erro = json!({"codigo": e.codigo.nome(), "mensagem": e.mensagem});
            if let Some(d) = &e.detalhes {
                erro["detalhes"] = d.clone();
            }
            json!({"ok": false, "erro": erro})
        }
    };
    mascarar_valor(&mut v);
    v
}

/// Escreve o resultado e devolve o código de saída. Falha ao escrever (saída
/// fechada) não muda o código: o que foi feito, foi feito.
pub fn escrever(
    resultado: &Resultado,
    json: bool,
    saida: &mut impl Write,
    erros: &mut impl Write,
) -> i32 {
    if let Ok(s) = resultado {
        for a in &s.avisos {
            let _ = writeln!(erros, "aviso: {}", mascara::mascarar(a));
        }
    }
    if json {
        let v = json_do_resultado(resultado);
        let _ = serde_json::to_writer_pretty(&mut *saida, &v);
        let _ = writeln!(saida);
    } else {
        match resultado {
            Ok(s) if !s.texto.is_empty() => {
                let texto = mascara::mascarar(&s.texto);
                let _ = writeln!(saida, "{}", texto.trim_end());
            }
            Ok(_) => {}
            Err(e) => {
                let _ = writeln!(erros, "erro: {}", mascara::mascarar(&e.mensagem));
            }
        }
    }
    let _ = saida.flush();
    let _ = erros.flush();
    match resultado {
        Ok(_) => 0,
        Err(e) => e.codigo.saida(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn escrito(r: &Resultado, json: bool) -> (i32, String, String) {
        let (mut o, mut e) = (Vec::new(), Vec::new());
        let c = escrever(r, json, &mut o, &mut e);
        (
            c,
            String::from_utf8(o).unwrap(),
            String::from_utf8(e).unwrap(),
        )
    }

    #[test]
    fn nenhum_codigo_e_2() {
        for c in Codigo::TODOS {
            assert_ne!(c.saida(), 2, "{c:?}");
            assert_ne!(c.saida(), 0, "{c:?}");
            assert_eq!(
                serde_json::to_value(c).unwrap(),
                Value::String(c.nome().into())
            );
        }
        assert!(CODIGOS_DE_SAIDA.iter().all(|(c, _)| *c != 2));
    }

    #[test]
    fn sucesso_em_texto_e_em_json() {
        let r: Resultado =
            Ok(Saida::nova(json!({"n": 1}), "Tudo certo.").com_aviso("algo a notar"));
        let (c, o, e) = escrito(&r, false);
        assert_eq!(
            (c, o.as_str(), e.as_str()),
            (0, "Tudo certo.\n", "aviso: algo a notar\n")
        );
        let (c, o, e) = escrito(&r, true);
        assert_eq!(c, 0);
        let v: Value = serde_json::from_str(&o).unwrap();
        assert_eq!(v, json!({"ok": true, "dados": {"n": 1}}));
        assert_eq!(e, "aviso: algo a notar\n");
    }

    #[test]
    fn erro_em_texto_e_em_json() {
        let r: Resultado = Err(ErroAdmin::nao_encontrado(
            "a conexão \"x\" não está cadastrada",
        ));
        let (c, o, e) = escrito(&r, false);
        assert_eq!(c, 3);
        assert!(o.is_empty());
        assert_eq!(e, "erro: a conexão \"x\" não está cadastrada\n");
        let (c, o, e) = escrito(&r, true);
        assert_eq!(c, 3);
        assert!(e.is_empty());
        let v: Value = serde_json::from_str(&o).unwrap();
        assert_eq!(
            v,
            json!({"ok": false, "erro": {"codigo": "nao_encontrado", "mensagem": "a conexão \"x\" não está cadastrada"}})
        );
    }

    #[test]
    fn erro_com_detalhes_leva_os_dados_no_json() {
        let r: Resultado = Err(ErroAdmin::conflito("em uso").com_detalhes(json!({"usos": [1]})));
        let (c, o, _) = escrito(&r, true);
        assert_eq!(c, 4);
        let v: Value = serde_json::from_str(&o).unwrap();
        assert_eq!(v["erro"]["detalhes"], json!({"usos": [1]}));
        // Sem detalhes, o campo não aparece.
        let r: Resultado = Err(ErroAdmin::conflito("em uso"));
        let (_, o, _) = escrito(&r, true);
        let v: Value = serde_json::from_str(&o).unwrap();
        assert!(v["erro"].get("detalhes").is_none());
    }

    #[test]
    fn segredo_conhecido_nunca_sai() {
        let segredo = "tok-saida-admin-9f8e7d";
        mascara::registrar_texto(segredo);
        let r: Resultado = Ok(Saida::nova(
            json!({"lista": [format!("x {segredo}")]}),
            format!("valor {segredo}"),
        )
        .com_aviso(segredo));
        for json in [false, true] {
            let (_, o, e) = escrito(&r, json);
            assert!(!o.contains(segredo) && !e.contains(segredo), "{o}{e}");
        }
        let r: Resultado = Err(ErroAdmin::falha_externa(format!("recusado: {segredo}")));
        for json in [false, true] {
            let (_, o, e) = escrito(&r, json);
            assert!(!o.contains(segredo) && !e.contains(segredo), "{o}{e}");
        }
        mascara::esquecer(segredo);
    }
}
