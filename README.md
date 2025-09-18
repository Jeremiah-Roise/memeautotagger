# This is by no means a complete or useful application at this point in time.
#### Purpose:
Help you find the meme you want and help generate sensible filenames for them.
##### method:
This application finds all the images in a directory and it's subdirectories and passes them into a vision enabled LLM hosted by Ollama and gets a structured output with a suggested filename,
description and tags, it then saves this information in a sqlite database (this part of the application is currently disabled) when the rocket web server starts it generates (embeds?)
the information in the database into a vector database that is then used to search for various memes from your library
I wrote this little application to practice using Rust web technologies, LLM's and semantic search.

##### Notes:
- The style is supposed to be minimal / terminal style, which is a style I like but am not good at creating for better examples please check out **US Graphics Company** [𝕏](https://x.com/usgraphics) | [🌐](https://usgraphics.com/)

<img width="1582" height="856" alt="image" src="https://github.com/user-attachments/assets/b6074ed4-08a8-4522-9219-8264fc3149f7" />
