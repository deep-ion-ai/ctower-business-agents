//! Ajuda em texto e esquema JSON do `cba admin`, gerados do registro (#493).

use serde_json::{Value, json};

use super::registro::{self, Acao, Credencial, Grupo, Opcao};
use super::saida::{CODIGOS_DE_SAIDA, Codigo};

/// Versão do formato do esquema. Muda só quando um campo existente muda de
/// sentido ou sai; campos novos não mudam.
pub const FORMATO_DO_ESQUEMA: u32 = 1;

fn codigos_em_texto() -> String {
    CODIGOS_DE_SAIDA
        .iter()
        .map(|(c, q)| format!("  {c}  {q}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn colunas(linhas: &[(String, &str)]) -> String {
    let largura = linhas
        .iter()
        .map(|(a, _)| a.chars().count())
        .max()
        .unwrap_or(0);
    linhas
        .iter()
        .map(|(a, b)| format!("  {a:<largura$}  {b}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn globais() -> String {
    colunas(
        &registro::GLOBAIS
            .iter()
            .map(|(n, d)| (n.to_string(), *d))
            .collect::<Vec<_>>(),
    )
}

/// `cba admin --help`.
pub fn geral(grupos: &[Grupo]) -> String {
    let lista = colunas(
        &grupos
            .iter()
            .map(|g| (g.nome.to_string(), g.descricao))
            .chain([(
                "esquema".to_string(),
                "descreve grupos, ações, opções e códigos de saída (use com --json)",
            )])
            .collect::<Vec<_>>(),
    );
    format!(
        "cba admin: administração do app pela linha de comando\n\n\
         Uso:\n  cba admin <grupo> <ação> [argumentos] [opções]\n  \
         cba admin <grupo> --help\n  cba admin esquema --json\n\n\
         Grupos:\n{lista}\n\n\
         Opções em todos os comandos:\n{}\n\n\
         Códigos de saída:\n{}\n\n\
         Nunca pergunta nada. Ações destrutivas exigem --confirmar (sem ela, só explicam o que \
         fariam). Credenciais entram só por --credencial-stdin ou --credencial-env NOME.\n\
         Funciona com o app aberto ou fechado. Guia: docs/cli.md.",
        globais(),
        codigos_em_texto()
    )
}

/// `cba admin <grupo> --help`.
pub fn do_grupo(g: &Grupo) -> String {
    let acoes = colunas(
        &g.acoes
            .iter()
            .map(|a| (a.nome.to_string(), a.descricao))
            .collect::<Vec<_>>(),
    );
    format!(
        "cba admin {}: {}\n\nUso:\n  cba admin {} <ação> [argumentos] [opções]\n  \
         cba admin {} <ação> --help\n\nAções:\n{acoes}\n\nOpções em todos os comandos:\n{}",
        g.nome,
        g.descricao,
        g.nome,
        g.nome,
        globais()
    )
}

fn rotulo_opcao(o: &Opcao) -> String {
    match o.valor {
        Some(v) => format!("--{} {v}", o.nome),
        None => format!("--{}", o.nome),
    }
}

/// `cba admin <grupo> <ação> --help`.
pub fn da_acao(g: &Grupo, a: &Acao) -> String {
    let mut uso = format!("cba admin {} {}", g.nome, a.nome);
    for arg in a.argumentos {
        if arg.obrigatorio {
            uso.push_str(&format!(" <{}>", arg.nome));
        } else {
            uso.push_str(&format!(" [<{}>]", arg.nome));
        }
    }
    let opcoes = a.todas_as_opcoes();
    for o in opcoes.iter().filter(|o| o.obrigatoria) {
        uso.push_str(&format!(" {}", rotulo_opcao(o)));
    }
    if opcoes.iter().any(|o| !o.obrigatoria) {
        uso.push_str(" [opções]");
    }
    let mut texto = format!("{uso}\n\n{}\n", a.descricao);
    if !a.argumentos.is_empty() {
        let linhas: Vec<(String, &str)> = a
            .argumentos
            .iter()
            .map(|x| (format!("<{}>", x.nome), x.descricao))
            .collect();
        texto.push_str(&format!("\nArgumentos:\n{}\n", colunas(&linhas)));
    }
    if !opcoes.is_empty() {
        let descricoes: Vec<String> = opcoes
            .iter()
            .map(|o| {
                let mut d = o.descricao.to_string();
                if o.obrigatoria {
                    d.push_str(" (obrigatória)");
                }
                if o.repetivel {
                    d.push_str(" (pode repetir)");
                }
                d
            })
            .collect();
        let linhas: Vec<(String, &str)> = opcoes
            .iter()
            .zip(&descricoes)
            .map(|(o, d)| (rotulo_opcao(o), d.as_str()))
            .collect();
        texto.push_str(&format!("\nOpções:\n{}\n", colunas(&linhas)));
    }
    if a.destrutiva {
        texto.push_str(
            "\nAção destrutiva: sem --confirmar, sai com código 1 e explica o que faria.\n",
        );
    }
    if !a.retorno.is_empty() {
        texto.push_str(&format!("\nCom --json, \"dados\" traz: {}.\n", a.retorno));
    }
    texto.push_str(&format!("\nOpções em todos os comandos:\n{}", globais()));
    texto
}

fn opcao_json(o: &Opcao) -> Value {
    json!({
        "nome": format!("--{}", o.nome),
        "valor": o.valor,
        "obrigatoria": o.obrigatoria,
        "repetivel": o.repetivel,
        "descricao": o.descricao,
    })
}

/// `cba admin esquema`: tudo o que um agente precisa para usar o CLI sem ler a
/// ajuda em texto.
pub fn esquema(grupos: &[Grupo]) -> Value {
    let grupos: Vec<Value> = grupos
        .iter()
        .map(|g| {
            let acoes: Vec<Value> = g
                .acoes
                .iter()
                .map(|a| {
                    json!({
                        "nome": a.nome,
                        "comando": format!("cba admin {} {}", g.nome, a.nome),
                        "descricao": a.descricao,
                        "retorno": a.retorno,
                        "destrutiva": a.destrutiva,
                        "simulavel": a.simulavel,
                        "credencial": match a.credencial {
                            Credencial::Nenhuma => "nenhuma",
                            Credencial::Opcional => "opcional",
                            Credencial::Obrigatoria => "obrigatoria",
                        },
                        "argumentos": a.argumentos.iter().map(|x| json!({
                            "nome": x.nome,
                            "obrigatorio": x.obrigatorio,
                            "descricao": x.descricao,
                        })).collect::<Vec<_>>(),
                        "opcoes": a.todas_as_opcoes().into_iter().map(opcao_json).collect::<Vec<_>>(),
                    })
                })
                .collect();
            json!({"nome": g.nome, "descricao": g.descricao, "acoes": acoes})
        })
        .collect();
    json!({
        "formato": FORMATO_DO_ESQUEMA,
        "versao": cba_core::VERSAO,
        "uso": "cba admin <grupo> <ação> [argumentos] [opções]",
        "opcoes_globais": registro::GLOBAIS.iter().map(|(n, d)| json!({"nome": n, "descricao": d})).collect::<Vec<_>>(),
        "saida": {
            "texto": "padrão: resumo legível em pt-BR no stdout; erro no stderr",
            "json": {
                "sucesso": {"ok": true, "dados": "o retorno da ação"},
                "erro": {"ok": false, "erro": {"codigo": "um dos códigos de erro", "mensagem": "texto em pt-BR", "detalhes": "opcional: dados estruturados do erro (os passos de um teste que falhou, quem usa uma conexão)"}},
            },
            "avisos": "sempre no stderr",
        },
        "codigos_de_saida": CODIGOS_DE_SAIDA.iter().map(|(c, q)| json!({"codigo": c, "quando": q})).collect::<Vec<_>>(),
        "codigos_de_erro": Codigo::TODOS.iter().map(|c| json!({"codigo": c.nome(), "saida": c.saida()})).collect::<Vec<_>>(),
        "credenciais": "só por --credencial-stdin (uma linha na entrada padrão) ou --credencial-env NOME; nunca como argumento",
        "grupos": grupos,
    })
}
