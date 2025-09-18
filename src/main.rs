use rocket_dyn_templates::{Template, context};
use rusqlite::{named_params, Connection, Result};
use serde_json;
use base64::Engine;
use ollama_rs::{
    coordinator::Coordinator,
    generation::{
        chat::ChatMessage, images::Image, parameters::{FormatType, JsonSchema, JsonStructure},
        embeddings::request::GenerateEmbeddingsRequest
    },
    Ollama,
};
use tokio::runtime::Runtime;
use std::{clone, path::Path, vec};
use rocket::{data, figment::providers::Data, fs::NamedFile, request, response, Rocket, State};

use std::{fs, path::PathBuf};
use serde::Deserialize;
use sahomedb::prelude::*;

const PROMPT: &str = "Describe this image";

fn classify_memes() {
    let rt = Runtime::new().unwrap();
    rt.block_on(async {
        let conn = Connection::open("./data.db").expect("could not open database.");
        ImageMetaData::create_table(&conn);
        let image_list = find_image_files(PathBuf::from("/home/jroise/Pictures/memes/")).await.expect("failed");
            
        for imagepath in image_list {
            match process_image(&imagepath).await {
                Err(e) => eprintln!("Error: {}", e),
                Ok(mut meta) => {
                    meta.original_filename = imagepath.into_os_string().into_string().expect("could not write path to string");
                    meta.save_to_db(&conn).expect("could not save to db")
                },
            }
        }
    });
}

async fn process_image(filepath: &PathBuf) -> Result<ImageMetaData, Box<dyn std::error::Error>> {
    // Download the image and encode it to base64
    let bytes = std::fs::read(filepath)?;
    let base64_image = base64::engine::general_purpose::STANDARD.encode(&bytes);

    // Create an Image struct from the base64 string
    let image = Image::from_base64(&base64_image);

    // Create a GenerationRequest with the model and prompt, adding the image
    let history = vec![];
    let ollama = Ollama::default();
    let format = FormatType::StructuredJson(Box::new(JsonStructure::new::<ImageMetaData>()));

    let mut coordinator = Coordinator::new(ollama, "gemma3:27b".to_string(), history).format(format);
    let message = ChatMessage::user(PROMPT.to_string());
    let message = message.add_image(image);


    // Send the request to the model and get the response
    let resp = coordinator.chat(vec![message]).await?;
    //println!("Assistant: {}", &resp.message.content);
    let meta = serde_json::from_str::<ImageMetaData>(&resp.message.content)?;
    println!("suggestedFilename: {}", &meta.suggested_filename);
    println!("Description: {}", &meta.description);
    println!("Tags: {:#?}", &meta.tags);
    
    Ok(meta)
}

#[allow(dead_code)]
#[derive(JsonSchema, Deserialize, Debug, serde::Serialize)]
struct ImageMetaData {
    original_filename: String,
    suggested_filename: String,
    description: String,
    tags: Vec<String>
}

impl ImageMetaData {
    fn save_to_db(&self, conn: &Connection) -> Result<(), Box<dyn std::error::Error>> {
        let mut statement = conn.prepare(
            "INSERT INTO image_metadata (original_filename, suggested_filename, description, tags) VALUES (?, ?, ?, ?)",
            )?;
        
        statement.execute([self.original_filename.to_string(), self.suggested_filename.clone(), self.description.clone(), self.tags.join(",").to_string()])?;
        Ok(())
    }
    fn create_table(conn: &Connection) {
        let _ = conn.execute(
            "
            CREATE TABLE image_metadata (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                original_filename TEXT NOT NULL,
                suggested_filename TEXT NOT NULL,
                description TEXT NOT NULL,
                tags TEXT NOT NULL
            );
            "
        ,[]);
    }
}

fn find_image_by_tags(conn: &Connection, filename: &str) -> Result<ImageMetaData, Box<dyn std::error::Error>> {
    let mut statement = conn.prepare(
        "SELECT original_filename, suggested_filename, description, tags FROM image_metadata WHERE tags LIKE :name OR description like :name")?;
    
    println!("{}", format!("'%{}%'", &filename));
    let row = statement.query_row(named_params! {":name": format!("%{}%", &filename)}, |row| {
        let original_filename = row.get(0)?;
        let suggested_filename = row.get(1)?;
        let description = row.get(2)?;
        let tags_string: String = row.get(3)?;
        let tags = tags_string.split(',').map(|s| s.to_string()).collect();
        
        Ok(ImageMetaData {
            original_filename,
            suggested_filename,
            description,
            tags,
        })
    })?;
    
    Ok(row)
}

fn get_image_at_index(conn: &Connection, rowid: &u32) -> Result<ImageMetaData, Box<dyn std::error::Error>> {
    let mut statement = conn.prepare(
        "SELECT original_filename, suggested_filename, description, tags FROM image_metadata WHERE ROWID = :name")?;
    
    println!("{}", format!("{}", &rowid));
    let row = statement.query_row(named_params! {":name": format!("{}", &rowid)}, |row| {
        let original_filename = row.get(0)?;
        let suggested_filename = row.get(1)?;
        let description = row.get(2)?;
        let tags_string: String = row.get(3)?;
        let tags = tags_string.split(',').map(|s| s.to_string()).collect();
        
        Ok(ImageMetaData {
            original_filename,
            suggested_filename,
            description,
            tags,
        })
    })?;
    
    Ok(row)
}


async fn find_image_files(dir: PathBuf) -> Result<Vec<PathBuf>, Box<dyn std::error::Error>> {
    let mut image_files = Vec::new();
    
    // Common image file extensions
    let image_extensions = ["jpg", "jpeg", "png", "webp"];
    
    // Read the current directory
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        
        // Check if it's a file
        if path.is_file() {
            // Get the file extension
            if let Some(extension) = path.extension() {
                if let Some(ext_str) = extension.to_str() {
                    // Check if the extension matches any image extension (case insensitive)
                    if image_extensions.contains(&ext_str.to_lowercase().as_str()) {
                                image_files.push(path);
                    }
                }
            }
        }
    }
    
    Ok(image_files)
}


#[macro_use] extern crate rocket;

#[get("/")]
fn index() -> Template {
    Template::render("index", context! {})
}

#[get("/browse")]
fn browse() -> Template {
    Template::render("browse", context! {})
}

#[get("/browse/<index>")]
fn browse_api(mut index: u32) -> Template {
    index += 1;

    let conn = Connection::open("./data.db").expect("could not open database.");
    //let mut images_to_load = Vec::<ImageMetaData>::new();
    //for i in 0..5 {
    //    match get_image_at_index(&conn, &index) {
    //        Ok(image_data) => {images_to_load.push(image_data); index += 1;},
    //        Err(err) => println!("{}", err),
    //    }
    //}

    let mut image: ImageMetaData = get_image_at_index(&conn, &index).unwrap();
    image.original_filename = image.original_filename.replace("/home/jroise/Pictures/memes/", "");

    let html = Template::render("browse_item", context! {index: index, imagedata: image});
    html
}

#[post("/api/search", data = "<search_entry>")]
async fn return_search(search_entry: String, app_state: &State<AppState>) -> Template {
    let conn = app_state.database.lock().await;
    let ollama = Ollama::default();
    let search_vector = embed_text(&ollama, &search_entry.replace("search_entry=", "")).await;

    let mut index = 0;
    if search_vector.is_none() == false {
        println!("{:#?}", app_state.search_data_collection.list());
        let test = app_state.search_data_collection.search(&search_vector.unwrap(), 1).unwrap();
        if let Metadata::Integer(inside) = test[0].data {
            index = inside as u32;

        }
        println!("{:#?}", index);
    }
    let data = get_image_at_index(&conn, &index).unwrap();
    Template::render("search_result", context! {name:&data.original_filename, tags:data.tags , description:data.description, imagepath:&data.original_filename.clone().replace("/home/jroise/Pictures/memes/", "")})
}

#[get("/test/<file..>")]
async fn files(file: PathBuf) -> Option<NamedFile> {
    NamedFile::open(Path::new("/home/jroise/Pictures/memes/").join(file)).await.ok()
}

struct AppState {
    search_data_collection: Collection,
    database: tokio::sync::Mutex<Connection>,
}
impl AppState {
    const SEARCH_COLLECTION: &str = "search_collection";
    fn load_app_state() -> AppState {
        let db = Connection::open("./data.db").expect("could not open database.");
        let vectordb = Database::open("data/test").unwrap();
        let config = Config::default();
        let mut collection = vectordb.get_collection(AppState::SEARCH_COLLECTION).unwrap_or(Collection::new(&config));
        if vectordb.is_empty() {
            let mut vectors = Vec::<Record>::new();
            {
                let ollama = Ollama::default();
                let mut stmt = db.prepare("SELECT original_filename, suggested_filename, description, tags, ROWID FROM image_metadata").unwrap();
                let mut results = stmt.query([]).unwrap();
                let rt = Runtime::new().unwrap();
                while let Some(row) = results.next().unwrap() {
                    let _original_filename = row.get::<usize, String>(0).unwrap();
                    let description = row.get::<usize, String>(2).unwrap();
                    let _tags = row.get::<usize, String>(3).unwrap();
                    let rowid = row.get::<usize, usize>(4).unwrap();

                        rt.block_on(async {
                        if let Some(test) = embed_text(&ollama, &description).await {
                            let empt = Metadata::Integer(rowid);
                            vectors.push(Record::new(&test, &empt));

                        }
                    })

                }
            }
            let _ = collection.insert_many(&vectors);
        }
        AppState { database: db.into(), search_data_collection: collection}
    }

    fn save_collection(&self) -> () {
        let mut db = Database::new("data/test").unwrap();
        db.save_collection(AppState::SEARCH_COLLECTION, &self.search_data_collection).unwrap();
        ()
    }
}

// Helper: Generate embeddings using Ollama
async fn embed_text(ollama: &Ollama, text: &str) -> Option<Vector> {
        let request = GenerateEmbeddingsRequest::new("all-minilm:l6-v2".to_string(), text.into());
        //let response = ollama.generate_embeddings(request).await.unwrap().context("Failed to generate embeddings")?;
        let response = ollama.generate_embeddings(request).await;
        if let Ok(something) = response {
            Some(Vector {0:something.embeddings.get(0).unwrap().clone()})
        }
        else {
            None
        }
}


#[launch]
fn rocket() -> _ {
    let state = AppState::load_app_state();
    //let records : Vec<Record> = Record::many_random(128, 100);
    //let collection = Collection::build(&Config::default(), &records);
    let build = rocket::build().mount("/", routes![index, files, return_search, browse, browse_api]).attach(Template::fairing());
    build.manage(state)
}



