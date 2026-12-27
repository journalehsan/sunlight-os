fn main() {
    if let Err(error) = sun_llm::Service::new(sun_llm::Config::from_env()).run() {
        eprintln!("sun-llmd: {error}");
        std::process::exit(1);
    }
}
