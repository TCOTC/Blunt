struct User {
    _active: bool,
    _username: String,
    email: String,
    _sign_in_count: u64,
}

fn main() {
    let user = build_user();
    println!("User email: {}", user.email);
}

fn build_user() -> User {

    let mut user1 = User {
        _active: true,
        _username: String::from("someusername123"),
        email: String::from("someone@example.com"),
        _sign_in_count: 1,
    };

    user1.email = String::from("anotheremail@example.com");
    user1
}