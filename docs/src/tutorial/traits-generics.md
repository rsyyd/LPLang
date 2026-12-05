# Traits & Generics

> **Status: design target.** This page describes features that are not
> implemented in the Stage 0 subset yet. See [Status](../intro/status.md)
> for what works today.


```lp
trait Display {
    fn fmt(&self) -> string;
}

impl Display for User {
    fn fmt(&self) -> string {
        format!("{} <{}>", self.name, self.email)
    }
}

fn print_all<T: Display>(items: Vec<T>) {
    for item in items { print(item.fmt()) }
}
```