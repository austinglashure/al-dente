import json


class Cart:
    def add(self, item):
        return validate(item)

    def save(self):
        return json.dumps(self)


def validate(item):
    return item


def checkout(cart):
    cart.add("a")
    cart.add("b")
    return close(cart)


checkout(Cart())
