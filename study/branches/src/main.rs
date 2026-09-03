// fn main() {
//     let a = fun();
//     println!("The value of a is: {a}");
// }

// fn fun() -> i32 {
//     let a = true;
//     if a { 42 } else { 0 }
// }

fn main() {
    let condition = true;

    let number: i32 = if condition { 5 } else { "six" };

    println!("The value of number is: {number}");
}