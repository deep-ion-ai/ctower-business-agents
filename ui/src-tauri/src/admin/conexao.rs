//! Grupo `conexao` do `cba admin` (#494): as conexões externas (GitHub, GitLab,
//! Jira, bancos) que as telas de Configurações › Conexões cadastram.
//!
//! As ações chamam as mesmas funções que os comandos Tauri chamam
//! ([`crate::conexoes`]): validação do descritor, trava, gravação atômica,
//! aviso às telas, regra de "em uso". Aqui ficam só a leitura dos argumentos, a
//! checagem prévia que decide o código de saída e a saída em texto e JSON.
//!
//! O valor de uma credencial nunca sai daqui: entra por `--credencial-stdin` ou
//! `--credencial-env NOME` e vai direto para o chaveiro. Os comandos devolvem a
//! *fonte* da credencial (e se há valor guardado), nunca o valor.

use std::collections::BTreeMap;

use cba_repos::Secret;
use cba_repos::demanda::Ferramentas;
use cba_repos::prontidao::{Integracao, Situacao};
use cba_repos::providers::{
    Conexao, DescritorProvider, FonteCredencial, TipoCampo, TipoFonte, todos,
};
use serde_json::json;

use super::registro::{Acao, Argumento, Contexto, Credencial, Entrada, Grupo, Opcao};
use super::saida::{ErroAdmin, Resultado, Saida};
use crate::conexoes::{self, ConexaoVista, UsoConexao};
use cba_core::dados::DiretorioDados;

const ID: Argumento = Argumento {
    nome: "id",
    descricao: "identificador da conexão (veja cba admin conexao listar)",
    obrigatorio: true,
};

const OPCAO: Opcao = Opcao {
    nome: "opcao",
    valor: Some("CHAVE=VALOR"),
    obrigatoria: false,
    repetivel: true,
    descricao: "opção do tipo (veja cba admin conexao tipos); pode repetir. Em editar, \
                CHAVE= (vazio) remove a opção",
};

const FONTES: &str = "chaveiro (o app guarda o valor), comando:<cmd> (comando que imprime a \
                      credencial), cli (login da CLI do provider), arquivo:<caminho> ou nenhuma";

const ENDERECO: Opcao = Opcao::valor(
    "endereco",
    "URL",
    false,
    "endereço no formato do tipo; sem ele, vale o padrão do tipo, se houver",
);

const FONTE: Opcao = Opcao::valor(
    "credencial",
    "FONTE",
    false,
    "de onde vem a credencial (só a fonte, nunca o valor): chaveiro, comando:<cmd>, cli, \
     arquivo:<caminho> ou nenhuma",
);

const RETORNO_VISTA: &str = "a conexão como a tela mostra: conexao {id, nome, tipo, endereco, \
    credencial {fonte, ...}, opcoes}, rotuloTipo, icone, credencialGuardada (só na fonte \
    chaveiro), usos [{projeto, nomeProjeto, onde}] e ultimoTeste {pronta, quandoMs, resumo}";

const TIPOS: Acao = Acao {
    nome: "tipos",
    descricao: "Lista os tipos de conexão: capacidades, formato do endereço, fontes de \
                credencial aceitas, campos de --opcao e os passos do teste.",
    retorno: "lista de descritores {tipo, rotulo, icone, capacidades, endereco_padrao, \
              formato_endereco, fontes_aceitas [{fonte, rotulo}], fonte_padrao, campos_opcoes, \
              passos_prontidao}",
    argumentos: &[],
    opcoes: &[],
    destrutiva: false,
    simulavel: false,
    credencial: Credencial::Nenhuma,
    executar: tipos,
};

const LISTAR: Acao = Acao {
    nome: "listar",
    descricao: "Lista as conexões: tipo, endereço, fonte da credencial (sem o valor), último \
                teste e os projetos que usam.",
    retorno: "lista de conexões, cada uma como em mostrar",
    argumentos: &[],
    opcoes: &[],
    destrutiva: false,
    simulavel: false,
    credencial: Credencial::Nenhuma,
    executar: listar,
};

const MOSTRAR: Acao = Acao {
    nome: "mostrar",
    descricao: "Mostra uma conexão (sem o valor da credencial).",
    retorno: RETORNO_VISTA,
    argumentos: &[ID],
    opcoes: &[],
    destrutiva: false,
    simulavel: false,
    credencial: Credencial::Nenhuma,
    executar: mostrar,
};

const CRIAR: Acao = Acao {
    nome: "criar",
    descricao: "Cadastra uma conexão. Com --credencial-stdin ou --credencial-env, guarda o valor \
                no chaveiro (fonte chaveiro, a padrão dos tipos que a aceitam).",
    retorno: RETORNO_VISTA,
    argumentos: &[],
    opcoes: &[
        Opcao::valor(
            "tipo",
            "TIPO",
            true,
            "tipo da conexão (veja cba admin conexao tipos)",
        ),
        Opcao::valor("nome", "NOME", true, "nome que o analista vê"),
        ENDERECO,
        OPCAO,
        FONTE,
    ],
    destrutiva: false,
    simulavel: false,
    credencial: Credencial::Opcional,
    executar: criar,
};

const EDITAR: Acao = Acao {
    nome: "editar",
    descricao: "Altera uma conexão: só o que for passado muda. O tipo e o endereço de uma \
                conexão em uso por projetos não mudam.",
    retorno: RETORNO_VISTA,
    argumentos: &[ID],
    opcoes: &[
        Opcao::valor("tipo", "TIPO", false, "novo tipo da conexão"),
        Opcao::valor("nome", "NOME", false, "novo nome"),
        ENDERECO,
        OPCAO,
        FONTE,
    ],
    destrutiva: false,
    simulavel: false,
    credencial: Credencial::Opcional,
    executar: editar,
};

const CREDENCIAL: Acao = Acao {
    nome: "credencial",
    descricao: "Guarda no chaveiro a credencial de uma conexão com a fonte chaveiro. O valor \
                vem só por --credencial-stdin ou --credencial-env e nunca é mostrado.",
    retorno: "id, nome e credencialGuardada",
    argumentos: &[ID],
    opcoes: &[],
    destrutiva: false,
    simulavel: false,
    credencial: Credencial::Obrigatoria,
    executar: credencial,
};

const TESTAR: Acao = Acao {
    nome: "testar",
    descricao: "Roda os passos de prontidão do tipo e mostra a orientação de quem falhou. Sai \
                com código 5 se algum passo falhar (os passos vêm em erro.detalhes no --json).",
    retorno: "titulo, pronta e passos [{id, rotulo, situacao (ok, falhou ou pulado), detalhe, \
              orientacao}]",
    argumentos: &[ID],
    opcoes: &[],
    destrutiva: false,
    simulavel: false,
    credencial: Credencial::Nenhuma,
    executar: testar,
};

const REMOVER: Acao = Acao {
    nome: "remover",
    descricao: "Remove a conexão e o token que o app guardou para ela. Recusa (código 4) se \
                algum projeto a usa, listando quais.",
    retorno: "removida (id)",
    argumentos: &[ID],
    opcoes: &[],
    destrutiva: true,
    simulavel: false,
    credencial: Credencial::Nenhuma,
    executar: remover,
};

pub const GRUPO: Grupo = Grupo {
    nome: "conexao",
    descricao: "conexões externas (GitHub, GitLab, Jira, bancos) usadas pelos projetos",
    acoes: &[
        TIPOS, LISTAR, MOSTRAR, CRIAR, EDITAR, CREDENCIAL, TESTAR, REMOVER,
    ],
};

// ---------------------------------------------------------------- ações

fn ferramentas() -> Ferramentas {
    Ferramentas::default()
}

fn tipos(_: &Contexto, _: &Entrada) -> Resultado {
    let resumos = todos().resumos();
    let mut texto = String::new();
    for (r, d) in resumos.iter().zip(todos().iter()) {
        if !texto.is_empty() {
            texto.push('\n');
        }
        texto.push_str(&descrever_tipo(r, d));
    }
    Ok(Saida::nova(resumos, texto))
}

fn listar(ctx: &Contexto, _: &Entrada) -> Resultado {
    let f = ferramentas();
    let lista =
        conexoes::listar(&ctx.dados, f.chaveiro.as_ref()).map_err(ErroAdmin::falha_externa)?;
    let texto = if lista.is_empty() {
        "Nenhuma conexão cadastrada. Crie uma com: cba admin conexao criar --tipo <tipo> --nome <nome>"
            .to_string()
    } else {
        lista
            .iter()
            .map(resumo_em_linha)
            .collect::<Vec<_>>()
            .join("\n")
    };
    Ok(Saida::nova(lista, texto))
}

fn mostrar(ctx: &Contexto, e: &Entrada) -> Resultado {
    let id = id_do(e)?;
    let v = vista(&ctx.dados, &ferramentas(), id)?;
    let texto = descrever(&v);
    Ok(Saida::nova(v, texto))
}

fn criar(ctx: &Contexto, e: &Entrada) -> Resultado {
    let campos = Campos::ler(e)?;
    let segredo = e.credencial()?;
    criar_conexao(&ctx.dados, &ferramentas(), campos, segredo)
}

fn editar(ctx: &Contexto, e: &Entrada) -> Resultado {
    let campos = Campos::ler(e)?;
    let segredo = e.credencial()?;
    editar_conexao(&ctx.dados, &ferramentas(), id_do(e)?, campos, segredo)
}

fn credencial(ctx: &Contexto, e: &Entrada) -> Resultado {
    let segredo = e.credencial()?.ok_or_else(|| {
        ErroAdmin::uso("falta a credencial: use --credencial-stdin ou --credencial-env NOME")
    })?;
    guardar_credencial(&ctx.dados, &ferramentas(), id_do(e)?, &segredo)
}

fn testar(ctx: &Contexto, e: &Entrada) -> Resultado {
    testar_conexao(&ctx.dados, &ferramentas(), id_do(e)?)
}

fn remover(ctx: &Contexto, e: &Entrada) -> Resultado {
    remover_conexao(&ctx.dados, &ferramentas(), id_do(e)?, e)
}

fn id_do(e: &Entrada) -> Result<&str, ErroAdmin> {
    e.argumento("id")
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .ok_or_else(|| ErroAdmin::uso("falta o argumento <id>"))
}

// ------------------------------------------------------------ a lógica

/// O que `criar` e `editar` recebem, já lido (sem o segredo).
#[derive(Debug, Default)]
struct Campos {
    tipo: Option<String>,
    nome: Option<String>,
    endereco: Option<String>,
    credencial: Option<FonteCredencial>,
    /// `chave=valor` na ordem em que vieram.
    opcoes: Vec<(String, String)>,
}

impl Campos {
    fn ler(e: &Entrada) -> Result<Self, ErroAdmin> {
        let mut opcoes = Vec::new();
        for o in e.valores(OPCAO.nome) {
            let Some((chave, valor)) = o.split_once('=') else {
                return Err(ErroAdmin::uso(format!(
                    "--opcao espera chave=valor, recebeu \"{o}\""
                )));
            };
            let chave = chave.trim();
            if chave.is_empty() {
                return Err(ErroAdmin::uso(format!(
                    "--opcao espera chave=valor, recebeu \"{o}\""
                )));
            }
            opcoes.push((chave.to_string(), valor.trim().to_string()));
        }
        let texto = |nome: &str| e.valor(nome).map(|v| v.trim().to_string());
        Ok(Campos {
            tipo: texto("tipo"),
            nome: texto("nome"),
            endereco: texto("endereco"),
            credencial: e.valor(FONTE.nome).map(fonte_de_texto).transpose()?,
            opcoes,
        })
    }

    fn vazio(&self) -> bool {
        self.tipo.is_none()
            && self.nome.is_none()
            && self.endereco.is_none()
            && self.credencial.is_none()
            && self.opcoes.is_empty()
    }
}

/// `chaveiro`, `comando:<cmd>`, `cli`, `arquivo:<caminho>` ou `nenhuma`.
fn fonte_de_texto(texto: &str) -> Result<FonteCredencial, ErroAdmin> {
    let texto = texto.trim();
    let (nome, resto) = match texto.split_once(':') {
        Some((n, r)) => (n.trim(), Some(r.trim())),
        None => (texto, None),
    };
    let sem_resto = |f: FonteCredencial| match resto {
        None => Ok(f),
        Some(_) => Err(ErroAdmin::validacao(format!(
            "a fonte \"{nome}\" não leva valor depois de \":\""
        ))),
    };
    match nome {
        "chaveiro" => sem_resto(FonteCredencial::Chaveiro {
            conta: String::new(),
        }),
        "cli" => sem_resto(FonteCredencial::Cli),
        "nenhuma" => sem_resto(FonteCredencial::Nenhuma),
        "comando" => Ok(FonteCredencial::Comando {
            cmd: resto.unwrap_or("").to_string(),
        }),
        "arquivo" => Ok(FonteCredencial::Arquivo {
            caminho: resto.unwrap_or("").to_string(),
        }),
        _ => Err(ErroAdmin::validacao(format!(
            "fonte de credencial desconhecida: \"{texto}\". Use {FONTES}"
        ))),
    }
}

fn fonte_do_tipo(t: TipoFonte) -> FonteCredencial {
    match t {
        TipoFonte::Chaveiro => FonteCredencial::Chaveiro {
            conta: String::new(),
        },
        TipoFonte::Cli => FonteCredencial::Cli,
        TipoFonte::Nenhuma => FonteCredencial::Nenhuma,
        TipoFonte::Comando => FonteCredencial::Comando { cmd: String::new() },
        TipoFonte::Arquivo => FonteCredencial::Arquivo {
            caminho: String::new(),
        },
    }
}

fn descritor(tipo: &str) -> Result<&'static dyn DescritorProvider, ErroAdmin> {
    todos().get(tipo).ok_or_else(|| {
        ErroAdmin::validacao(format!(
            "tipo de conexão desconhecido: \"{tipo}\". Tipos: {}. Veja: cba admin conexao tipos",
            todos()
                .iter()
                .map(|d| d.tipo())
                .collect::<Vec<_>>()
                .join(", ")
        ))
    })
}

fn cadastradas(dados: &DiretorioDados) -> Result<Vec<Conexao>, ErroAdmin> {
    conexoes::conexoes(dados).map_err(ErroAdmin::falha_externa)
}

fn achar(lista: &[Conexao], id: &str) -> Result<Conexao, ErroAdmin> {
    lista.iter().find(|c| c.id == id).cloned().ok_or_else(|| {
        ErroAdmin::nao_encontrado(format!(
            "a conexão \"{id}\" não está cadastrada. Veja: cba admin conexao listar"
        ))
    })
}

fn usos_de(dados: &DiretorioDados, id: &str) -> Result<Vec<UsoConexao>, ErroAdmin> {
    Ok(conexoes::usos(dados)
        .map_err(ErroAdmin::falha_externa)?
        .remove(id)
        .unwrap_or_default())
}

fn nomes_dos_usos(usos: &[UsoConexao]) -> String {
    let mut v: Vec<String> = usos
        .iter()
        .map(|u| format!("{} ({})", u.nome_projeto, u.onde))
        .collect();
    v.sort_unstable();
    v.dedup();
    v.join(", ")
}

fn vista(dados: &DiretorioDados, f: &Ferramentas, id: &str) -> Result<ConexaoVista, ErroAdmin> {
    conexoes::listar(dados, f.chaveiro.as_ref())
        .map_err(ErroAdmin::falha_externa)?
        .into_iter()
        .find(|v| v.conexao.id == id)
        .ok_or_else(|| {
            ErroAdmin::nao_encontrado(format!(
                "a conexão \"{id}\" não está cadastrada. Veja: cba admin conexao listar"
            ))
        })
}

/// Erro de uma função comum de [`crate::conexoes`] (texto), no código certo.
/// As checagens que decidem o código já rodaram antes; o que sobra é a
/// gravação (disco, trava) ou uma corrida com outro processo.
fn da_gravacao(msg: String) -> ErroAdmin {
    if msg.contains("não foram gravadas") || msg.contains("está inacessível") {
        ErroAdmin::falha_externa(msg)
    } else if msg.contains("é usada por") || msg.contains("já existe uma conexão") {
        ErroAdmin::conflito(msg)
    } else if msg.contains("não está cadastrada") {
        ErroAdmin::nao_encontrado(msg)
    } else {
        ErroAdmin::validacao(msg)
    }
}

/// A validação do descritor e as checagens de conflito, antes de gravar. `atual`
/// é o `id` da própria conexão numa edição.
fn conferir(
    d: &dyn DescritorProvider,
    c: &Conexao,
    lista: &[Conexao],
    atual: Option<&str>,
    com_segredo: bool,
) -> Result<(), ErroAdmin> {
    // A conta do chaveiro é posta ao gravar; para validar, uma provisória.
    let mut para_validar = c.clone();
    if let FonteCredencial::Chaveiro { conta } = &mut para_validar.credencial
        && conta.trim().is_empty()
    {
        *conta = conexoes::conta_da_conexao("nova");
    }
    d.validar(&para_validar).map_err(ErroAdmin::validacao)?;
    if com_segredo && !matches!(c.credencial, FonteCredencial::Chaveiro { .. }) {
        return Err(ErroAdmin::validacao(format!(
            "o app só guarda a credencial na fonte chaveiro, e esta conexão usa \"{}\". Para \
             guardá-la aqui, passe --credencial chaveiro",
            c.credencial.tipo().as_str()
        )));
    }
    let nome = c.nome.trim().to_lowercase();
    if let Some(outra) = lista
        .iter()
        .find(|o| Some(o.id.as_str()) != atual && o.nome.trim().to_lowercase() == nome)
    {
        return Err(ErroAdmin::conflito(format!(
            "já existe uma conexão chamada \"{}\" ({}). Veja: cba admin conexao listar",
            outra.nome.trim(),
            outra.id
        )));
    }
    Ok(())
}

fn guardar_no_chaveiro(
    dados: &DiretorioDados,
    f: &Ferramentas,
    c: &Conexao,
    segredo: &Secret,
) -> Result<(), ErroAdmin> {
    conexoes::guardar_credencial(dados, &c.id, segredo.expose(), f.chaveiro.as_ref()).map_err(|e| {
        ErroAdmin::falha_externa(format!(
            "a conexão \"{}\" foi gravada, mas a credencial não foi guardada: {e}. Guarde de \
             novo com: cba admin conexao credencial {} --credencial-stdin",
            c.id, c.id
        ))
    })
}

fn criar_conexao(
    dados: &DiretorioDados,
    f: &Ferramentas,
    campos: Campos,
    segredo: Option<Secret>,
) -> Resultado {
    let tipo = campos
        .tipo
        .ok_or_else(|| ErroAdmin::uso("falta a opção --tipo TIPO"))?;
    let nome = campos
        .nome
        .ok_or_else(|| ErroAdmin::uso("falta a opção --nome NOME"))?;
    let d = descritor(&tipo)?;
    let lista = cadastradas(dados)?;
    let credencial = match campos.credencial {
        Some(c) => c,
        // Com um valor para guardar, a fonte é o chaveiro, se o tipo a aceita.
        None if segredo.is_some() && d.fontes_aceitas().contains(&TipoFonte::Chaveiro) => {
            fonte_do_tipo(TipoFonte::Chaveiro)
        }
        None => fonte_do_tipo(d.fonte_padrao()),
    };
    let nova = Conexao {
        id: String::new(),
        nome,
        tipo,
        endereco: campos
            .endereco
            .unwrap_or_else(|| d.endereco_padrao().to_string()),
        credencial,
        opcoes: campos.opcoes.into_iter().collect::<BTreeMap<_, _>>(),
    };
    conferir(d, &nova, &lista, None, segredo.is_some())?;
    let salva = conexoes::salvar(dados, nova).map_err(da_gravacao)?;
    if let Some(s) = &segredo {
        guardar_no_chaveiro(dados, f, &salva, s)?;
    }
    let v = vista(dados, f, &salva.id)?;
    let texto = format!("Conexão criada.\n{}", descrever(&v));
    Ok(Saida::nova(v, texto))
}

fn editar_conexao(
    dados: &DiretorioDados,
    f: &Ferramentas,
    id: &str,
    campos: Campos,
    segredo: Option<Secret>,
) -> Resultado {
    let lista = cadastradas(dados)?;
    let atual = achar(&lista, id)?;
    if campos.vazio() && segredo.is_none() {
        return Err(ErroAdmin::uso(
            "nada a alterar: passe ao menos uma opção (--nome, --endereco, --tipo, --opcao, \
             --credencial, --credencial-stdin ou --credencial-env)",
        ));
    }
    let mut nova = atual.clone();
    if let Some(t) = campos.tipo {
        nova.tipo = t;
    }
    if let Some(n) = campos.nome {
        nova.nome = n;
    }
    if let Some(e) = campos.endereco {
        nova.endereco = e;
    }
    match campos.credencial {
        // Continua no chaveiro: mantém a conta que já tinha.
        Some(FonteCredencial::Chaveiro { .. })
            if matches!(atual.credencial, FonteCredencial::Chaveiro { .. }) => {}
        Some(c) => nova.credencial = c,
        None => {}
    }
    for (chave, valor) in campos.opcoes {
        if valor.is_empty() {
            nova.opcoes.remove(&chave);
        } else {
            nova.opcoes.insert(chave, valor);
        }
    }
    let d = descritor(&nova.tipo)?;
    conferir(d, &nova, &lista, Some(id), segredo.is_some())?;
    // O tipo e o endereço de uma conexão em uso não mudam: os projetos guardam
    // o endereço dela.
    let endereco = d
        .normalizar_endereco(&nova.endereco)
        .map_err(ErroAdmin::validacao)?;
    if nova.tipo != atual.tipo || endereco != atual.endereco {
        let usos = usos_de(dados, id)?;
        if !usos.is_empty() {
            return Err(ErroAdmin::conflito(format!(
                "a conexão \"{}\" é usada por {}: o tipo e o endereço dela não mudam enquanto \
                 ela estiver em uso (cadastre uma conexão nova e troque nos projetos)",
                atual.nome,
                nomes_dos_usos(&usos)
            ))
            .com_detalhes(json!({ "usos": usos })));
        }
    }
    let salva = conexoes::salvar(dados, nova).map_err(da_gravacao)?;
    if let Some(s) = &segredo {
        guardar_no_chaveiro(dados, f, &salva, s)?;
    }
    let v = vista(dados, f, &salva.id)?;
    let texto = format!("Conexão alterada.\n{}", descrever(&v));
    Ok(Saida::nova(v, texto))
}

fn guardar_credencial(
    dados: &DiretorioDados,
    f: &Ferramentas,
    id: &str,
    segredo: &Secret,
) -> Resultado {
    let c = achar(&cadastradas(dados)?, id)?;
    if !matches!(c.credencial, FonteCredencial::Chaveiro { .. }) {
        return Err(ErroAdmin::validacao(format!(
            "a credencial da conexão \"{}\" não fica no chaveiro do app (fonte: {}). Para \
             guardá-la aqui: cba admin conexao editar {} --credencial chaveiro",
            c.id,
            c.credencial.tipo().as_str(),
            c.id
        )));
    }
    conexoes::guardar_credencial(dados, id, segredo.expose(), f.chaveiro.as_ref())
        .map_err(ErroAdmin::falha_externa)?;
    Ok(Saida::nova(
        json!({"id": c.id, "nome": c.nome, "credencialGuardada": true}),
        format!(
            "Credencial guardada no chaveiro para \"{}\" ({}).",
            c.nome, c.id
        ),
    ))
}

fn testar_conexao(dados: &DiretorioDados, f: &Ferramentas, id: &str) -> Resultado {
    let c = achar(&cadastradas(dados)?, id)?;
    let i = conexoes::testar(dados, id, f).map_err(ErroAdmin::falha_externa)?;
    let texto = descrever_teste(&c, &i);
    let dados_json = json!({
        "titulo": i.titulo,
        "pronta": i.pronta(),
        "passos": i.passos,
    });
    if i.pronta() {
        Ok(Saida::nova(dados_json, texto))
    } else {
        Err(ErroAdmin::falha_externa(texto).com_detalhes(dados_json))
    }
}

fn remover_conexao(dados: &DiretorioDados, f: &Ferramentas, id: &str, e: &Entrada) -> Resultado {
    let c = achar(&cadastradas(dados)?, id)?;
    let usos = usos_de(dados, id)?;
    if !usos.is_empty() {
        return Err(ErroAdmin::conflito(format!(
            "a conexão \"{}\" não pode ser removida: ela é usada por {}. Troque a conexão nesses \
             projetos antes",
            c.nome,
            nomes_dos_usos(&usos)
        ))
        .com_detalhes(json!({ "usos": usos })));
    }
    let token = matches!(&c.credencial, FonteCredencial::Chaveiro { conta }
        if *conta == conexoes::conta_da_conexao(id));
    e.exigir_confirmacao(&format!(
        "Removeria a conexão \"{}\" ({}){}",
        c.nome,
        c.id,
        if token {
            " e o token que o app guardou para ela no chaveiro"
        } else {
            ""
        }
    ))?;
    conexoes::remover(dados, id, f.chaveiro.as_ref()).map_err(da_gravacao)?;
    Ok(Saida::nova(
        json!({ "removida": c.id }),
        format!("Conexão \"{}\" ({}) removida.", c.nome, c.id),
    ))
}

// ----------------------------------------------------------- texto

fn descrever_fonte(c: &Conexao, guardada: Option<bool>) -> String {
    match &c.credencial {
        FonteCredencial::Chaveiro { conta } => format!(
            "chaveiro (conta {conta}), {}",
            match guardada {
                Some(true) => "valor guardado",
                Some(false) => "sem valor guardado",
                None => "valor não verificado",
            }
        ),
        FonteCredencial::Comando { cmd } => format!("comando: {cmd}"),
        FonteCredencial::Cli => "login da CLI do provider".into(),
        FonteCredencial::Arquivo { caminho } => format!("arquivo: {caminho}"),
        FonteCredencial::Nenhuma => "nenhuma".into(),
    }
}

fn resumo_em_linha(v: &ConexaoVista) -> String {
    let c = &v.conexao;
    let mut s = format!(
        "{} ({}) — {}, {}; credencial: {}",
        c.nome,
        c.id,
        v.rotulo_tipo,
        c.endereco,
        descrever_fonte(c, v.credencial_guardada)
    );
    match &v.ultimo_teste {
        Some(t) => s.push_str(&format!(
            "; último teste: {}",
            if t.pronta { "pronta" } else { "falhou" }
        )),
        None => s.push_str("; nunca testada"),
    }
    if !v.usos.is_empty() {
        s.push_str(&format!("; usada por {}", nomes_dos_usos(&v.usos)));
    }
    s
}

fn descrever(v: &ConexaoVista) -> String {
    let c = &v.conexao;
    let mut s = format!(
        "{} ({})\n  Tipo: {} ({})\n  Endereço: {}\n  Credencial: {}\n",
        c.nome,
        c.id,
        v.rotulo_tipo,
        c.tipo,
        c.endereco,
        descrever_fonte(c, v.credencial_guardada)
    );
    if !c.opcoes.is_empty() {
        let o: Vec<String> = c.opcoes.iter().map(|(k, v)| format!("{k}={v}")).collect();
        s.push_str(&format!("  Opções: {}\n", o.join(", ")));
    }
    s.push_str(&match &v.ultimo_teste {
        Some(t) => format!(
            "  Último teste: {} ({})\n",
            if t.pronta { "pronta" } else { "falhou" },
            t.resumo
        ),
        None => "  Último teste: nunca testada\n".into(),
    });
    s.push_str(&if v.usos.is_empty() {
        "  Usada por: nenhum projeto".to_string()
    } else {
        format!("  Usada por: {}", nomes_dos_usos(&v.usos))
    });
    s
}

fn descrever_teste(c: &Conexao, i: &Integracao) -> String {
    let mut s = format!(
        "Teste da conexão \"{}\" ({}): {}",
        c.nome,
        i.titulo,
        if i.pronta() { "pronta" } else { "falhou" }
    );
    for p in &i.passos {
        let marca = match p.situacao {
            Situacao::Ok => "ok",
            Situacao::Falhou => "falhou",
            Situacao::Pulado => "pulado",
        };
        s.push_str(&format!("\n  [{marca}] {}", p.rotulo));
        if let Some(d) = &p.detalhe {
            s.push_str(&format!(": {d}"));
        }
        if p.situacao == Situacao::Falhou
            && let Some(o) = &p.orientacao
        {
            s.push_str(&format!("\n      Como resolver: {o}"));
        }
    }
    s
}

fn descrever_tipo(r: &cba_repos::providers::ResumoDescritor, d: &dyn DescritorProvider) -> String {
    let caps: Vec<&str> = r.capacidades.iter().map(|c| c.as_str()).collect();
    let mut s = format!("{} — {} ({})\n", r.tipo, r.rotulo, caps.join(", "));
    s.push_str(&format!(
        "  Endereço: {}{}\n",
        r.formato_endereco,
        if r.endereco_padrao.is_empty() {
            String::new()
        } else {
            format!(" (padrão {})", r.endereco_padrao)
        }
    ));
    let fontes: Vec<String> = r
        .fontes_aceitas
        .iter()
        .map(|f| {
            let nome = match f.fonte {
                TipoFonte::Comando => "comando:<cmd>".to_string(),
                TipoFonte::Arquivo => "arquivo:<caminho>".to_string(),
                outra => outra.as_str().to_string(),
            };
            if f.fonte == r.fonte_padrao {
                format!("{nome} (padrão)")
            } else {
                nome
            }
        })
        .collect();
    s.push_str(&format!("  --credencial: {}\n", fontes.join(", ")));
    for c in &r.campos_opcoes {
        let tipo = match &c.tipo {
            TipoCampo::Texto => "texto".to_string(),
            TipoCampo::Numero { min, max } => format!("número de {min} a {max}"),
            TipoCampo::Escolha { opcoes } => opcoes
                .iter()
                .map(|o| o.valor)
                .collect::<Vec<_>>()
                .join(" | "),
            TipoCampo::Booleano => "true | false".to_string(),
        };
        s.push_str(&format!(
            "  --opcao {}=<{tipo}>{}{}: {}\n",
            c.chave,
            c.padrao
                .map(|p| format!(" (padrão {p})"))
                .unwrap_or_default(),
            if c.obrigatorio { " [obrigatória]" } else { "" },
            c.ajuda
        ));
    }
    let passos: Vec<&str> = d.passos_prontidao().iter().map(|p| p.rotulo).collect();
    s.push_str(&format!("  Teste: {}\n", passos.join("; ")));
    s
}

#[cfg(test)]
#[path = "conexao_tests.rs"]
mod tests;
