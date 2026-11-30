fn main() {
    println!("{}", api::openapi::spec().to_json().expect("openapi json"));
}
