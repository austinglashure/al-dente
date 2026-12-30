import { price } from "./price";

export class Till {
  ring(n: number) {
    return price(n);
  }
}

export const run = () => new Till().ring(1);

run();
